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

mod files;
mod listeners;
mod queue;

pub use files::{expand_directory_glob, read_file_from_offset, TailReadResult};
pub use listeners::{
    start_http_jsonl_loopback_listener, start_tcp_loopback_listener, start_udp_loopback_listener,
    LoopbackListenerHandle,
};
pub use queue::{bounded_intake_queue, IntakeReceiver, IntakeSender, RawIntakeItem};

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
