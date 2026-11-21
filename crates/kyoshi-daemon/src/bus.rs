use kyoshi_core::Event;
use tokio::sync::broadcast;

const CAPACITY: usize = 1024;

/// Fan-out for every state change; slow subscribers lag rather than block publishers.
#[derive(Debug, Clone)]
pub struct EventBus {
    tx: broadcast::Sender<Event>,
}

impl EventBus {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(CAPACITY);
        return Self { tx };
    }

    pub fn publish(&self, event: Event) {
        let _ = self.tx.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        return self.tx.subscribe();
    }
}

impl Default for EventBus {
    fn default() -> Self {
        return Self::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyoshi_core::TaskId;

    #[tokio::test]
    async fn subscribers_each_receive_events() {
        let bus = EventBus::new();
        let (mut a, mut b) = (bus.subscribe(), bus.subscribe());
        bus.publish(Event::TaskDone { id: TaskId(1) });
        assert_eq!(a.recv().await.unwrap(), Event::TaskDone { id: TaskId(1) });
        assert_eq!(b.recv().await.unwrap(), Event::TaskDone { id: TaskId(1) });
    }

    #[test]
    fn publish_without_subscribers_is_fine() {
        EventBus::new().publish(Event::MessagePinned { id: None });
    }
}
