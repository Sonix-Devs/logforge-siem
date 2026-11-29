use super::*;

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

