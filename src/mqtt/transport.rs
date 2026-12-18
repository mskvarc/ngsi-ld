//! The one capability a receiver needs from an MQTT client: subscribing to topics and receiving the messages the server
//! delivers to them.

use crate::{
    mqtt::{Message, TopicFilter},
    subscription::MqttQos,
};
use std::error::Error;

/// Subscribes to topics of an MQTT server and receives the messages it delivers.
///
/// The [`Receiver`](crate::mqtt::Receiver) reads every message; a transport only subscribes and moves them. Implement
/// it to use any MQTT client, over MQTT 3.1.1 or 5.0, or a test double. The `rumqttc` feature provides
/// `RumqttcV5Transport` and `RumqttcV311Transport`.
///
/// A transport owns its connection to the server, and every setting of it: the address, the credentials, TLS, the
/// keep-alive and the version of MQTT. It acknowledges the messages it receives as their quality of service asks.
///
/// It is `Send` because the receiver's serving future moves it to the task that runs it, and its futures are `Send`.
///
/// ```
/// use bytes::Bytes;
/// use ngsi_ld::{
///     mqtt::{Message, TopicFilter, TopicName, Transport},
///     subscription::MqttQos,
/// };
/// use std::{collections::VecDeque, convert::Infallible, future};
///
/// /// Grants every subscription, delivers the messages it holds, then waits for ever, for tests.
/// struct Replay(VecDeque<Message>);
///
/// impl Transport for Replay {
///     type Error = Infallible;
///
///     async fn subscribe(
///         &mut self,
///         _: &TopicFilter,
///         qos: MqttQos,
///     ) -> Result<Option<MqttQos>, Infallible> {
///         Ok(Some(qos))
///     }
///
///     async fn receive(&mut self) -> Result<Message, Infallible> {
///         match self.0.pop_front() {
///             Some(message) => Ok(message),
///             None => future::pending().await,
///         }
///     }
/// }
///
/// let topic: TopicName = "fleet/vehicles".parse()?;
/// let replay = Replay(VecDeque::from([Message::builder(topic, Bytes::new())
///     .qos(MqttQos::AtMostOnce)
///     .build()]));
/// # let _ = replay;
/// # Ok::<(), anyhow::Error>(())
/// ```
pub trait Transport: Send {
    /// Why the transport could not subscribe or receive a message: its connection to the server failed.
    type Error: Error + Send + Sync + 'static;

    /// Subscribes to `filter`, asking for its messages at `qos` at most, and completes once the server acknowledged the
    /// subscription: with the quality of service it granted, which may be lower than `qos`, or `None` when it refused
    /// the subscription.
    ///
    /// A message the transport receives before the acknowledgement, for a subscription made before, is kept for
    /// [`receive`](Transport::receive), in the order it arrived. A subscription whose future is dropped before it
    /// completes may still be made.
    ///
    /// # Errors
    ///
    /// Returns [`Transport::Error`] when the subscription could not be sent or its acknowledgement not received.
    fn subscribe(&mut self, filter: &TopicFilter, qos: MqttQos) -> impl Future<Output = Result<Option<MqttQos>, Self::Error>> + Send;

    /// Waits for the next message the server delivers, in the order the server delivered them.
    ///
    /// # Errors
    ///
    /// Returns [`Transport::Error`] when the connection failed, or the server delivered a packet the transport cannot
    /// read as a message.
    fn receive(&mut self) -> impl Future<Output = Result<Message, Self::Error>> + Send;
}
