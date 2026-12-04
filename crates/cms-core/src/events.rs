use serde_json::Value;
use tokio::sync::broadcast;

#[derive(Debug, Clone)]
pub struct Event {
    pub name: String,
    pub payload: Value,
}

/// In-process event bus. Subscribers get every event; filter by `name`.
#[derive(Clone)]
pub struct EventBus {
    tx: broadcast::Sender<Event>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBus {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(1024);
        Self { tx }
    }
    pub fn emit(&self, name: &str, payload: Value) {
        tracing::debug!(event = name, "event emitted");
        let _ = self.tx.send(Event { name: name.to_string(), payload });
    }
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.tx.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn emit_subscribe() {
        let b = EventBus::new();
        let mut rx = b.subscribe();
        b.emit("a.b", serde_json::json!({"x":1}));
        let e = rx.recv().await.unwrap();
        assert_eq!(e.name, "a.b");
    }
}
