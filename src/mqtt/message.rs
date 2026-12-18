//! A message an MQTT server delivered to a subscription.

use crate::{model::KeyValuePair, mqtt::TopicName, subscription::MqttQos};
use bon::bon;
use bytes::Bytes;

/// A message an MQTT server delivered to a subscription: the PUBLISH packet a [`Transport`](crate::mqtt::Transport)
/// received.
///
/// It holds the topic the message was published to, its payload, the quality of service it was delivered with, whether
/// the server delivered it as a retained message, and its user properties. A client of MQTT 3.1.1 receives no user
/// properties, and a server delivers a message at the lower of the quality of service it was published with and the
/// one the subscription was granted.
///
/// A transport builds one for each message it receives; the [`Receiver`](crate::mqtt::Receiver) reads its payload.
///
/// ```
/// use ngsi_ld::{
///     mqtt::{Message, TopicName},
///     subscription::MqttQos,
/// };
///
/// let message = Message::builder(
///     "fleet/vehicles".parse::<TopicName>()?,
///     r#"{"metadata":{},"body":{}}"#,
/// )
/// .qos(MqttQos::AtLeastOnce)
/// .user_property("origin", "fleet")
/// .build();
/// assert_eq!(message.topic().to_string(), "fleet/vehicles");
/// assert!(!message.is_retained());
/// assert_eq!(message.user_properties()[0].value(), "fleet");
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Message {
    /// The topic the message was published to.
    topic: TopicName,
    /// The payload.
    payload: Bytes,
    /// The quality of service the message was delivered with.
    qos: MqttQos,
    /// Whether the server delivered the message as a retained message.
    retained: bool,
    /// The user properties, in the order received.
    user_properties: Vec<KeyValuePair>,
}

#[bon]
impl Message {
    /// Starts a builder from the topic the message was published to and its payload. The quality of service is
    /// required; [`retained`](MessageBuilder::retained) marks a retained message, and
    /// [`user_property`](MessageBuilder::user_property) adds one user property each time it is called.
    #[builder]
    pub const fn new(
        #[builder(start_fn)] topic: TopicName,
        #[builder(start_fn, into)] payload: Bytes,
        #[builder(field)] retained: bool,
        #[builder(field)] user_properties: Vec<KeyValuePair>,
        qos: MqttQos,
    ) -> Message {
        Message {
            topic,
            payload,
            qos,
            retained,
            user_properties,
        }
    }

    /// Returns the topic the message was published to.
    #[must_use]
    pub const fn topic(&self) -> &TopicName {
        &self.topic
    }

    /// Returns the payload.
    #[must_use]
    pub const fn payload(&self) -> &Bytes {
        &self.payload
    }

    /// Returns the quality of service the message was delivered with.
    #[must_use]
    pub const fn qos(&self) -> MqttQos {
        self.qos
    }

    /// Whether the server delivered the message as a retained message: one it kept for the topic and delivered because
    /// the subscription was made, rather than as it was published.
    #[must_use]
    pub const fn is_retained(&self) -> bool {
        self.retained
    }

    /// Returns the user properties (MQTT 5.0 section 3.3.2.3.7), in the order received; a key may repeat.
    #[must_use]
    pub fn user_properties(&self) -> &[KeyValuePair] {
        &self.user_properties
    }
}

impl<S: message_builder::State> MessageBuilder<S> {
    /// Marks the message as a retained message, which the server kept for the topic and delivered because the
    /// subscription was made.
    pub const fn retained(mut self) -> Self {
        self.retained = true;
        self
    }

    /// Adds a user property, after those added before.
    pub fn user_property(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.user_properties.push(KeyValuePair::new(key, value));
        self
    }
}
