//! A receiver of notifications over MQTT: a subscription to the topics of an MQTT server that a broker publishes
//! notifications to (NGSI-LD clause 7), and the notifications it read, in the order they arrived.
//!
//! A subscription whose endpoint is an `mqtt` or `mqtts` URI gets its notifications through an MQTT server: the broker
//! publishes each to the topic the URI names, as an MQTT notification message, a JSON object whose `body` is the
//! notification and whose `metadata` stands for the header fields of the HTTP binding (clause 7.2). The `MQTT-QoS` and
//! `MQTT-Version` of the endpoint set how it publishes them
//! ([`Endpoint::mqtt_qos`](crate::subscription::Endpoint::mqtt_qos)).
//!
//! A [`Receiver`] subscribes to that topic through a [`Transport`], an MQTT client, and reads each message the server
//! delivers as one kind of notification. It returns the [`Serving`] future, which drives the transport until the
//! [`Notifications`] it fills are dropped. Each item the notifications yield is a [`Delivered`] notification, which
//! keeps the [`Message`] that carried it and the metadata of its payload, or the [`ReceiveError`] of a message the
//! receiver could not read. The receiver works the same over any transport: a transport only subscribes and moves
//! messages, and owns the connection, its settings and the version of MQTT it speaks.
//!
//! The `rumqttc` feature provides two transports over `rumqttc`, `RumqttcV5Transport` for MQTT 5.0 and
//! `RumqttcV311Transport` for MQTT 3.1.1, which fail with `RumqttcError`. A receiver that runs its own MQTT client
//! hands the payload of each message to [`MqttNotification::parse`](crate::subscription::MqttNotification::parse)
//! instead.
//!
//! ```
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() -> anyhow::Result<()> {
//! use ngsi_ld::{
//!     model::Lossless,
//!     mqtt::{Message, Receiver, TopicFilter, TopicName, Transport},
//!     subscription::MqttQos,
//! };
//! use std::{collections::VecDeque, convert::Infallible, future};
//!
//! /// Grants every subscription, delivers the messages it holds, then waits for ever, for tests.
//! struct Replay(VecDeque<Message>);
//!
//! impl Transport for Replay {
//!     type Error = Infallible;
//!
//!     async fn subscribe(&mut self, _: &TopicFilter, qos: MqttQos) -> Result<Option<MqttQos>, Infallible> {
//!         Ok(Some(qos))
//!     }
//!
//!     async fn receive(&mut self) -> Result<Message, Infallible> {
//!         match self.0.pop_front() {
//!             Some(message) => Ok(message),
//!             None => future::pending().await,
//!         }
//!     }
//! }
//!
//! let payload = concat!(
//!     r#"{"metadata":{"Content-Type":"application/json"},"body":{"#,
//!     r#""id":"urn:ngsi-ld:Notification:1","type":"Notification","#,
//!     r#""subscriptionId":"urn:ngsi-ld:Subscription:fleet","notifiedAt":"2024-05-01T10:00:00Z","data":[]}}"#
//! );
//! let topic: TopicName = "fleet/vehicles".parse()?;
//! let message = Message::builder(topic, payload).qos(MqttQos::AtLeastOnce).build();
//!
//! let mut receiver = Receiver::new(Replay(VecDeque::from([message])));
//! receiver.subscribe(&"fleet/vehicles".parse()?, MqttQos::ExactlyOnce).await?;
//! let (serving, mut notifications) = receiver.entities(Lossless::Normalized);
//! let serving = tokio::spawn(serving);
//!
//! if let Some(delivered) = notifications.next().await {
//!     let delivered = delivered?;
//!     println!("{} entities at {}", delivered.notification().data().len(), delivered.message().qos());
//! }
//! drop(notifications);
//! serving.await??;
//! # Ok(())
//! # }
//! ```
//!
//! # Receiving
//!
//! [`Receiver`], [`Serving`], [`Notifications`], [`Delivered`].
//!
//! # Transports
//!
//! [`Transport`], [`Message`], [`TopicName`], [`TopicFilter`]; with the `rumqttc` feature, `RumqttcV5Transport` and
//! `RumqttcV311Transport`.
//!
//! # Errors
//!
//! [`ReceiveError`], [`SubscribeError`], [`TopicError`]; with the `rumqttc` feature, `RumqttcError`.
//!
//! # Builders
//!
//! The builders of these types are in [`builders`].

#[cfg(feature = "rumqttc")]
pub use crate::mqtt::rumqttc::{RumqttcError, v5::RumqttcV5Transport, v311::RumqttcV311Transport};
pub use crate::mqtt::{
    delivered::Delivered,
    error::{ReceiveError, SubscribeError},
    message::Message,
    notifications::Notifications,
    receiver::Receiver,
    serving::Serving,
    topic::{TopicError, TopicFilter, TopicName},
    transport::Transport,
};

pub mod builders;
mod courier;
mod delivered;
mod error;
mod message;
mod notifications;
mod receiver;
#[cfg(feature = "rumqttc")]
mod rumqttc;
mod serving;
mod topic;
mod transport;
