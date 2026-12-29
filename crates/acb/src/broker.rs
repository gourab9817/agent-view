//! In-memory one-shot replies. Only the page can consume a pending sender.
use serde_json::Value;
use std::collections::HashMap;
use tokio::sync::oneshot;

#[derive(Default)]
pub struct Broker(HashMap<i64, oneshot::Sender<Value>>);
impl Broker {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn register(&mut self, id: i64) -> oneshot::Receiver<Value> {
        let (tx, rx) = oneshot::channel();
        self.0.insert(id, tx);
        rx
    }
    pub fn cancel(&mut self, id: i64) {
        self.0.remove(&id);
    }
    pub fn take(&mut self, id: i64) -> Option<oneshot::Sender<Value>> {
        self.0.remove(&id).filter(|tx| !tx.is_closed())
    }
    pub fn active(&self, id: i64) -> bool {
        self.0.get(&id).is_some_and(|tx| !tx.is_closed())
    }
    pub fn retain(&mut self, ids: &[i64]) {
        self.0.retain(|id, _| ids.contains(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terminal_wins_or_timeout_leaves_no_allow() {
        let mut broker = Broker::default();
        let mut rx = broker.register(1);
        broker.cancel(1);
        assert!(rx.try_recv().is_err());
        assert!(broker.take(1).is_none());
        let rx = broker.register(2);
        drop(rx);
        assert!(broker.take(2).is_none());
    }
    #[test]
    fn killing_the_broker_closes_waiters() {
        let mut b = Broker::default();
        let mut rx = b.register(3);
        drop(b);
        assert!(matches!(
            rx.try_recv(),
            Err(oneshot::error::TryRecvError::Closed)
        ));
    }
}
