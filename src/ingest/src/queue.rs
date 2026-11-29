use super::*;

#[derive(Debug, Clone)]
pub struct RawIntakeItem {
    pub source_id: i64,
    pub line: String,
    pub file_mtime: Option<DateTime<Utc>>,
}

#[derive(Clone)]
pub struct IntakeSender {
    tx: SyncSender<RawIntakeItem>,
    policy: DropPolicy,
    depth: Arc<AtomicUsize>,
    dropped_by_source: Arc<Mutex<BTreeMap<i64, u64>>>,
}

pub struct IntakeReceiver {
    rx: Receiver<RawIntakeItem>,
    depth: Arc<AtomicUsize>,
}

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

