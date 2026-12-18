//! [`Transport`](crate::mqtt::Transport) over `rumqttc` (feature `rumqttc`): the driver its MQTT 5.0 and MQTT 3.1.1
//! clients share, and the error of both.

use crate::{
    mqtt::{Message, TopicError, TopicFilter},
    subscription::MqttQos,
};
use rumqttc::{
    ClientError as V311ClientError,
    ConnectionError as V311ConnectionError,
    Outgoing,
    v5::{ClientError as V5ClientError, ConnectionError as V5ConnectionError},
};
use std::collections::VecDeque;

pub(super) mod v311;
pub(super) mod v5;

/// The number of requests the client of a transport queues for its event loop. A transport makes one request at a time,
/// and waits for it to be sent; a request a dropped subscription left behind takes one more place until it is sent.
const REQUESTS: usize = 16;

/// Why a client of `rumqttc` could not subscribe or receive a message: its connection to the server failed, or the
/// server delivered a message whose topic is not a topic name.
///
/// The error of `rumqttc` is its source.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct RumqttcError(Box<Cause>);

/// What failed in a client of `rumqttc`.
#[derive(Debug, thiserror::Error)]
enum Cause {
    /// The event loop of the MQTT 5.0 client did not take the subscription.
    #[error("the MQTT client could not queue the subscription")]
    V5Request(#[source] V5ClientError),
    /// The connection of the MQTT 5.0 client to the server failed.
    #[error("the connection to the MQTT server failed")]
    V5Connection(#[source] V5ConnectionError),
    /// The event loop of the MQTT 3.1.1 client did not take the subscription.
    #[error("the MQTT client could not queue the subscription")]
    V311Request(#[source] V311ClientError),
    /// The connection of the MQTT 3.1.1 client to the server failed.
    #[error("the connection to the MQTT server failed")]
    V311Connection(#[source] V311ConnectionError),
    /// The server delivered a message whose topic is not a topic name.
    #[error("the topic of a delivered message is not a topic name")]
    Topic(#[source] TopicError),
}

impl RumqttcError {
    /// The error of `cause`.
    fn new(cause: Cause) -> RumqttcError {
        RumqttcError(Box::new(cause))
    }
}

/// What one turn of the event loop of a client brought.
enum Step<P> {
    /// The server delivered the message `P`.
    Delivered(P),
    /// The client sent a subscription with this packet identifier.
    Sent(u16),
    /// The server acknowledged the subscription with the packet identifier `packet`, granting `granted`, or refusing it
    /// with none.
    Acknowledged {
        /// The packet identifier of the subscription.
        packet: u16,
        /// The quality of service granted, none for a refusal.
        granted: Option<MqttQos>,
    },
    /// Anything else: a connection, an acknowledgement of a message, a ping.
    Other,
}

impl<P> Step<P> {
    /// What the client sending `outgoing` brought: the packet identifier of a subscription it sent, or nothing the
    /// driver waits for.
    const fn outgoing(outgoing: &Outgoing) -> Step<P> {
        match outgoing {
            Outgoing::Subscribe(packet) => Step::Sent(*packet),
            Outgoing::Publish(_)
            | Outgoing::Unsubscribe(_)
            | Outgoing::PubAck(_)
            | Outgoing::PubRec(_)
            | Outgoing::PubRel(_)
            | Outgoing::PubComp(_)
            | Outgoing::PingReq
            | Outgoing::PingResp
            | Outgoing::Disconnect
            | Outgoing::AwaitAck(_) => Step::Other,
        }
    }
}

/// The client of one version of MQTT of `rumqttc`: what queues its requests, and its event loop.
trait Client: Send {
    /// A message the server delivered, as the client reads it.
    type Publish: Send;

    /// Queues a subscription to `filter` at `qos` at most for the event loop.
    fn request(&self, filter: &TopicFilter, qos: MqttQos) -> Result<(), RumqttcError>;

    /// Runs the event loop until it brings something: it connects first, when the client is not connected.
    fn step(&mut self) -> impl Future<Output = Result<Step<Self::Publish>, RumqttcError>> + Send;

    /// Drops every subscription the event loop holds for a later connection: queued and not taken, or taken back
    /// after the connection failed.
    fn forget_subscriptions(&mut self);

    /// The message `publish` is.
    fn message(publish: Self::Publish) -> Result<Message, RumqttcError>;
}

/// The transport over a client of `rumqttc`.
#[derive(Debug)]
struct Driver<C: Client> {
    /// The client.
    client: C,
    /// The messages delivered while a subscription waited for its acknowledgement, in the order they arrived.
    delivered: VecDeque<C::Publish>,
    /// How many subscriptions were queued and not sent yet.
    unsent: usize,
}

impl<C: Client> Driver<C> {
    /// The transport over `client`.
    const fn new(client: C) -> Driver<C> {
        Driver {
            client,
            delivered: VecDeque::new(),
            unsent: 0,
        }
    }

    /// Subscribes to `filter` at `qos` at most, and waits for the acknowledgement of that subscription.
    async fn subscribe(&mut self, filter: &TopicFilter, qos: MqttQos) -> Result<Option<MqttQos>, RumqttcError> {
        self.client.request(filter, qos)?;
        // The event loop sends the subscriptions in the order they were queued, so the subscriptions a dropped call
        // left behind are sent before this one.
        let mut ahead = self.unsent;
        self.unsent += 1;
        let mut sent = None;
        loop {
            match self.step().await? {
                Step::Delivered(publish) => self.delivered.push_back(publish),
                Step::Sent(packet) => {
                    self.unsent = self.unsent.saturating_sub(1);
                    match ahead.checked_sub(1) {
                        Some(left) => ahead = left,
                        None => sent = Some(packet),
                    }
                }
                Step::Acknowledged { packet, granted } if sent == Some(packet) => return Ok(granted),
                Step::Acknowledged { .. } | Step::Other => {}
            }
        }
    }

    /// Runs the event loop of the client once.
    ///
    /// A connection that fails leaves no subscription behind: the event loop would send the ones it holds on the next
    /// connection, or drop them unsent when the server starts a new session, and a later subscription would then take
    /// the acknowledgement of one of them, or wait for the sending of one that never comes.
    async fn step(&mut self) -> Result<Step<C::Publish>, RumqttcError> {
        let step = self.client.step().await;
        if step.is_err() {
            self.client.forget_subscriptions();
            self.unsent = 0;
        }
        step
    }

    /// Waits for the next message, those delivered while a subscription waited first.
    async fn receive(&mut self) -> Result<Message, RumqttcError> {
        loop {
            if let Some(publish) = self.delivered.pop_front() {
                return C::message(publish);
            }
            match self.step().await? {
                Step::Delivered(publish) => return C::message(publish),
                Step::Sent(_) => self.unsent = self.unsent.saturating_sub(1),
                Step::Acknowledged { .. } | Step::Other => {}
            }
        }
    }
}
