use ngsi_ld::{
    mqtt::{Message, TopicFilter, Transport},
    subscription::MqttQos,
};
use std::{
    collections::VecDeque,
    future,
    sync::{
        Arc,
        Mutex,
        PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

/// The failure of the connection of a scripted transport.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("the connection broke")]
pub(crate) struct Broken;

/// What a scripted transport does next: deliver a message, or fail.
type Delivery = Result<Message, Broken>;

/// The subscriptions a scripted transport was asked for, in order.
type Subscriptions = Arc<Mutex<Vec<(TopicFilter, MqttQos)>>>;

/// A transport whose subscriptions are answered with the grants it was given, the quality of service asked for once
/// they run out, and whose messages are the deliveries its [`Script`] sends.
#[derive(Debug)]
pub(crate) struct Scripted {
    /// The answers to the subscriptions, in turn.
    grants: VecDeque<Result<Option<MqttQos>, Broken>>,
    /// The deliveries the script sends.
    deliveries: UnboundedReceiver<Delivery>,
    /// The subscriptions asked for.
    subscriptions: Subscriptions,
    /// How many times a message was asked for.
    receives: Arc<AtomicUsize>,
}

/// The test's side of a scripted transport.
#[derive(Debug, Clone)]
pub(crate) struct Script {
    /// Sends the deliveries.
    deliveries: UnboundedSender<Delivery>,
    /// The subscriptions the transport was asked for.
    subscriptions: Subscriptions,
    /// How many times the transport was asked for a message.
    receives: Arc<AtomicUsize>,
}

impl Script {
    /// Has the transport deliver `message`.
    pub(crate) fn deliver(&self, message: Message) {
        self.deliveries.send(Ok(message)).unwrap();
    }

    /// Has the connection of the transport fail.
    pub(crate) fn fail(&self) {
        self.deliveries.send(Err(Broken)).unwrap();
    }

    /// The subscriptions the transport was asked for, in order.
    pub(crate) fn subscriptions(&self) -> Vec<(TopicFilter, MqttQos)> {
        self.subscriptions.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// How many times the transport was asked for a message.
    pub(crate) fn receives(&self) -> usize {
        self.receives.load(Ordering::SeqCst)
    }
}

/// A scripted transport answering its subscriptions with `grants` in turn, and its script.
pub(crate) fn scripted(grants: impl IntoIterator<Item = Result<Option<MqttQos>, Broken>>) -> (Scripted, Script) {
    let (sender, deliveries) = unbounded_channel();
    let subscriptions = Subscriptions::default();
    let receives = Arc::new(AtomicUsize::new(0));
    let transport = Scripted {
        grants: grants.into_iter().collect(),
        deliveries,
        subscriptions: Arc::clone(&subscriptions),
        receives: Arc::clone(&receives),
    };
    let script = Script {
        deliveries: sender,
        subscriptions,
        receives,
    };
    (transport, script)
}

impl Transport for Scripted {
    type Error = Broken;

    fn subscribe(&mut self, filter: &TopicFilter, qos: MqttQos) -> impl Future<Output = Result<Option<MqttQos>, Broken>> + Send {
        self.subscriptions.lock().unwrap_or_else(PoisonError::into_inner).push((filter.clone(), qos));
        future::ready(self.grants.pop_front().unwrap_or(Ok(Some(qos))))
    }

    async fn receive(&mut self) -> Result<Message, Broken> {
        self.receives.fetch_add(1, Ordering::SeqCst);
        match self.deliveries.recv().await {
            Some(delivery) => delivery,
            None => future::pending().await,
        }
    }
}
