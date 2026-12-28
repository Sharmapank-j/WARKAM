//! In-process event stream hub with monotonic sequencing and broadcast fan-out for SSE and live Observers.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::broadcast;
use warkam_core::{EventStreamBus, ExecutionEvent};

/// Lock-free broadcast hub assigning monotonic sequence numbers to `ExecutionEvent`s.
#[derive(Debug, Clone)]
pub struct EventStreamHub {
    sequence: Arc<AtomicU64>,
    tx: broadcast::Sender<ExecutionEvent>,
}

impl Default for EventStreamHub {
    fn default() -> Self {
        Self::new(0)
    }
}

impl EventStreamHub {
    pub fn new(initial_sequence: u64) -> Self {
        let (tx, _rx) = broadcast::channel(1024);
        Self {
            sequence: Arc::new(AtomicU64::new(initial_sequence)),
            tx,
        }
    }

    pub fn current_sequence(&self) -> u64 {
        self.sequence.load(Ordering::SeqCst)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ExecutionEvent> {
        self.tx.subscribe()
    }
}

impl EventStreamBus for EventStreamHub {
    fn publish(&self, event: ExecutionEvent) {
        let _ = self.tx.send(event);
    }

    fn next_sequence(&self) -> u64 {
        self.sequence.fetch_add(1, Ordering::SeqCst) + 1
    }
}
