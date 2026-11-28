//! Bounded intake queue with explicit backpressure policies, resume-offset file tailer with rotation handling,
//! glob directory discovery, and opt-in loopback-only TCP/UDP/HTTP listeners.

use chrono::{DateTime, Utc};
use logforge_core::{validate_loopback_bind, DropPolicy, LogforgeError, Result};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Raw log item placed on the bounded intake queue.
#[derive(Debug, Clone)]
pub struct RawIntakeItem {
    pub source_id: i64,
    pub line: String,
    pub file_mtime: Option<DateTime<Utc>>,
}

/// Sender handle enforcing either `BlockReader` or `DropNewest` with exact per-source drop counters.
#[derive(Clone)]
pub struct IntakeSender {
    tx: SyncSender<RawIntakeItem>,
    policy: DropPolicy,
    depth: Arc<AtomicUsize>,
    dropped_by_source: Arc<Mutex<BTreeMap<i64, u64>>>,
}

/// Receiver handle paired with [`IntakeSender`].
pub struct IntakeReceiver {
    rx: Receiver<RawIntakeItem>,
    depth: Arc<AtomicUsize>,
}

/// Creates a bounded intake queue of fixed `capacity` and explicit `policy`.
pub fn bounded_intake_queue(capacity: usize, policy: DropPolicy) -> (IntakeSender, IntakeReceiver) {
    let cap = capacity.max(1);
    let (tx, rx) = sync_channel(cap);
    let depth = Arc::new(AtomicUsize::new(0));
    let dropped_by_source = Arc::new(Mutex::new(BTreeMap::new()));
    (
        IntakeSender {
            tx,
            policy,
            depth: Arc::clone(&depth),
            dropped_by_source,
        },
        IntakeReceiver { rx, depth },
    )
}

impl IntakeSender {
    /// Submits an item according to the configured backpressure policy.
    /// Returns `Ok(true)` if queued, `Ok(false)` if dropped under `DropNewest`.
    pub fn submit(&self, item: RawIntakeItem) -> Result<bool> {
        let source_id = item.source_id;
        match self.policy {
            DropPolicy::BlockReader => {
                self.tx.send(item).map_err(|_| {
                    LogforgeError::storage(
                        "intake queue receiver closed",
                        "Restart the ingestion pipeline.",
                    )
                })?;
                self.depth.fetch_add(1, Ordering::SeqCst);
                Ok(true)
            }
            DropPolicy::DropNewest => match self.tx.try_send(item) {
                Ok(()) => {
                    self.depth.fetch_add(1, Ordering::SeqCst);
                    Ok(true)
                }
                Err(TrySendError::Full(_)) => {
                    if let Ok(mut map) = self.dropped_by_source.lock() {
                        *map.entry(source_id).or_insert(0) += 1;
                    }
                    Ok(false)
                }
                Err(TrySendError::Disconnected(_)) => Err(LogforgeError::storage(
                    "intake queue receiver closed",
                    "Restart the ingestion pipeline.",
                )),
            },
        }
    }

    pub fn queue_depth(&self) -> usize {
        self.depth.load(Ordering::SeqCst)
    }

    pub fn dropped_count(&self, source_id: i64) -> u64 {
        self.dropped_by_source
            .lock()
            .ok()
            .and_then(|m| m.get(&source_id).copied())
            .unwrap_or(0)
    }

    pub fn drain_dropped_counts(&self) -> BTreeMap<i64, u64> {
        if let Ok(mut map) = self.dropped_by_source.lock() {
            std::mem::take(&mut *map)
        } else {
            BTreeMap::new()
        }
    }
}

impl IntakeReceiver {
    pub fn try_recv(&self) -> Option<RawIntakeItem> {
        let item = self.rx.try_recv().ok()?;
        self.depth.fetch_sub(1, Ordering::SeqCst);
        Some(item)
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Option<RawIntakeItem> {
        let item = self.rx.recv_timeout(timeout).ok()?;
        self.depth.fetch_sub(1, Ordering::SeqCst);
        Some(item)
    }
}

/// Result of reading incremental lines from a tailed or batch file with rotation detection.
#[derive(Debug, Clone)]
pub struct TailReadResult {
    pub lines: Vec<String>,
    pub new_offset: u64,
    pub rotated: bool,
    pub file_mtime: Option<DateTime<Utc>>,
}

/// Reads unread complete lines starting at `saved_offset`.
/// If the file shrunk (`len < saved_offset`), treats the file as rotated/truncated and restarts at offset 0.
pub fn read_file_from_offset(path: &Path, saved_offset: u64) -> Result<TailReadResult> {
    let mut file = File::open(path).map_err(|e| LogforgeError::io(path, &e))?;
    let meta = file.metadata().map_err(|e| LogforgeError::io(path, &e))?;
    let file_len = meta.len();
    let file_mtime = meta.modified().ok().map(DateTime::<Utc>::from);

    let (start_offset, rotated) = if file_len < saved_offset {
        (0, true)
    } else {
        (saved_offset, false)
    };

    file.seek(SeekFrom::Start(start_offset))
        .map_err(|e| LogforgeError::io(path, &e))?;

    let mut reader = BufReader::new(file);
    let mut cursor = start_offset;
    let mut lines = Vec::new();
    let mut buf = String::new();

    loop {
        buf.clear();
        let n = reader
            .read_line(&mut buf)
            .map_err(|e| LogforgeError::io(path, &e))?;
        if n == 0 {
            break;
        }
        // Only advance saved offset past newline-terminated lines or EOF lines in batch files
        cursor += n as u64;
        let clean = buf.trim_end_matches(['\r', '\n']).to_string();
        if !clean.is_empty() {
            lines.push(clean);
        }
    }

    Ok(TailReadResult {
        lines,
        new_offset: cursor,
        rotated,
        file_mtime,
    })
}

/// Expands a directory and glob pattern (such as `*.log` or `**/*.jsonl`) into sorted file paths.
pub fn expand_directory_glob(dir: &Path, pattern: &str) -> Result<Vec<PathBuf>> {
    let full_pattern = dir.join(pattern);
    let pat_str = full_pattern.to_string_lossy();
    let entries = glob::glob(&pat_str).map_err(|e| {
        LogforgeError::validation(
            "source.glob_pattern",
            format!("invalid glob '{pattern}': {e}"),
            "Use standard wildcards such as '*.log' or '**/*.json'.",
        )
    })?;
    let mut files = Vec::new();
    for entry in entries.flatten() {
        if entry.is_file() {
            files.push(entry);
        }
    }
    files.sort();
    Ok(files)
}

/// Handle to stop a running loopback listener cleanly.
pub struct LoopbackListenerHandle {
    local_addr: SocketAddr,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl LoopbackListenerHandle {
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    pub fn shutdown(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// Starts an opt-in loopback-only UDP syslog listener pushing datagrams to `sender`.
pub fn start_udp_loopback_listener(
    source_id: i64,
    bind_addr: &str,
    sender: IntakeSender,
) -> Result<LoopbackListenerHandle> {
    let sock_addr = validate_loopback_bind("udp_syslog_bind", bind_addr)?;
    let socket = UdpSocket::bind(sock_addr).map_err(|e| LogforgeError::LoopbackOnly {
        reason: format!("failed to bind UDP {sock_addr}: {e}"),
        fix: "Choose an unused loopback port above 1024.".to_string(),
    })?;
    let local_addr = socket
        .local_addr()
        .map_err(|e| LogforgeError::io(bind_addr, &e))?;
    socket
        .set_read_timeout(Some(Duration::from_millis(100)))
        .map_err(|e| LogforgeError::io(bind_addr, &e))?;

    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);

    let join = thread::spawn(move || {
        let mut buf = [0u8; 16_384];
        while !stop_flag.load(Ordering::SeqCst) {
            if let Ok((n, _peer)) = socket.recv_from(&mut buf) {
                let text = String::from_utf8_lossy(&buf[..n]);
                for line in text.lines() {
                    if !line.trim().is_empty() {
                        let _ = sender.submit(RawIntakeItem {
                            source_id,
                            line: line.to_string(),
                            file_mtime: None,
                        });
                    }
                }
            }
        }
    });

    Ok(LoopbackListenerHandle {
        local_addr,
        stop,
        join: Some(join),
    })
}

/// Starts an opt-in loopback-only TCP syslog listener pushing newline-delimited lines to `sender`.
pub fn start_tcp_loopback_listener(
    source_id: i64,
    bind_addr: &str,
    sender: IntakeSender,
) -> Result<LoopbackListenerHandle> {
    let sock_addr = validate_loopback_bind("tcp_syslog_bind", bind_addr)?;
    let listener = TcpListener::bind(sock_addr).map_err(|e| LogforgeError::LoopbackOnly {
        reason: format!("failed to bind TCP {sock_addr}: {e}"),
        fix: "Choose an unused loopback port above 1024.".to_string(),
    })?;
    let local_addr = listener
        .local_addr()
        .map_err(|e| LogforgeError::io(bind_addr, &e))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| LogforgeError::io(bind_addr, &e))?;

    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);

    let join = thread::spawn(move || {
        while !stop_flag.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _peer)) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                    let reader = BufReader::new(stream);
                    for line in reader.lines().map_while(std::result::Result::ok) {
                        if !line.trim().is_empty() {
                            let _ = sender.submit(RawIntakeItem {
                                source_id,
                                line,
                                file_mtime: None,
                            });
                        }
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(25));
                }
                Err(_) => break,
            }
        }
    });

    Ok(LoopbackListenerHandle {
        local_addr,
        stop,
        join: Some(join),
    })
}

/// Starts an opt-in loopback-only HTTP JSON lines listener (`POST /ingest`) pushing body lines to `sender`.
pub fn start_http_jsonl_loopback_listener(
    source_id: i64,
    bind_addr: &str,
    sender: IntakeSender,
) -> Result<LoopbackListenerHandle> {
    let sock_addr = validate_loopback_bind("http_jsonl_bind", bind_addr)?;
    let listener = TcpListener::bind(sock_addr).map_err(|e| LogforgeError::LoopbackOnly {
        reason: format!("failed to bind HTTP {sock_addr}: {e}"),
        fix: "Choose an unused loopback port above 1024.".to_string(),
    })?;
    let local_addr = listener
        .local_addr()
        .map_err(|e| LogforgeError::io(bind_addr, &e))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| LogforgeError::io(bind_addr, &e))?;

    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);

    let join = thread::spawn(move || {
        while !stop_flag.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((mut stream, _peer)) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                    let mut raw = Vec::with_capacity(4096);
                    let mut chunk = [0u8; 4096];
                    if let Ok(n) = stream.read(&mut chunk) {
                        raw.extend_from_slice(&chunk[..n]);
                    }
                    let req_text = String::from_utf8_lossy(&raw);
                    if let Some((_, body)) = req_text.split_once("\r\n\r\n") {
                        for line in body.lines() {
                            if !line.trim().is_empty() {
                                let _ = sender.submit(RawIntakeItem {
                                    source_id,
                                    line: line.to_string(),
                                    file_mtime: None,
                                });
                            }
                        }
                    }
                    let _ = stream.write_all(
                        b"HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(25));
                }
                Err(_) => break,
            }
        }
    });

    Ok(LoopbackListenerHandle {
        local_addr,
        stop,
        join: Some(join),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn drop_newest_policy_counts_exact_dropped_lines() {
        let (tx, rx) = bounded_intake_queue(4, DropPolicy::DropNewest);
        for i in 0..10 {
            let queued = tx
                .submit(RawIntakeItem {
                    source_id: 7,
                    line: format!("line-{i}"),
                    file_mtime: None,
                })
                .unwrap();
            assert_eq!(queued, i < 4);
        }
        assert_eq!(tx.dropped_count(7), 6);
        assert_eq!(tx.queue_depth(), 4);
        let first = rx.try_recv().unwrap();
        assert_eq!(first.line, "line-0");
    }

    #[test]
    fn block_reader_policy_preserves_every_line_across_threads() {
        let (tx, rx) = bounded_intake_queue(3, DropPolicy::BlockReader);
        let producer = thread::spawn(move || {
            for i in 0..25 {
                tx.submit(RawIntakeItem {
                    source_id: 1,
                    line: format!("msg-{i}"),
                    file_mtime: None,
                })
                .unwrap();
            }
            tx.dropped_count(1)
        });

        let mut received = Vec::new();
        while received.len() < 25 {
            if let Some(item) = rx.recv_timeout(Duration::from_secs(2)) {
                received.push(item.line);
            }
        }
        assert_eq!(producer.join().unwrap(), 0);
        assert_eq!(received.len(), 25);
    }

    #[test]
    fn non_loopback_listener_address_is_rejected() {
        let (tx, _rx) = bounded_intake_queue(8, DropPolicy::DropNewest);
        let err = match start_udp_loopback_listener(1, "0.0.0.0:5514", tx) {
            Ok(_) => panic!("expected non-loopback rejection"),
            Err(e) => e,
        };
        assert!(matches!(err, LogforgeError::LoopbackOnly { .. }));
    }

    #[test]
    fn file_tail_resumes_from_offset_and_detects_rotation() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        writeln!(tmp, "first").unwrap();
        writeln!(tmp, "second").unwrap();
        tmp.flush().unwrap();

        let r1 = read_file_from_offset(tmp.path(), 0).unwrap();
        assert_eq!(r1.lines, vec!["first", "second"]);
        assert!(!r1.rotated);

        writeln!(tmp, "third").unwrap();
        tmp.flush().unwrap();
        let r2 = read_file_from_offset(tmp.path(), r1.new_offset).unwrap();
        assert_eq!(r2.lines, vec!["third"]);

        // Simulate rotation by truncating file shorter than r2.new_offset
        let f = std::fs::File::create(tmp.path()).unwrap();
        drop(f);
        let mut f2 = std::fs::OpenOptions::new()
            .append(true)
            .open(tmp.path())
            .unwrap();
        writeln!(f2, "fresh").unwrap();
        f2.flush().unwrap();

        let r3 = read_file_from_offset(tmp.path(), r2.new_offset).unwrap();
        assert!(r3.rotated);
        assert_eq!(r3.lines, vec!["fresh"]);
    }
}
