//! A notification as it was delivered: the message that carried it, and the notification read from its payload.

use crate::{mqtt::Message, subscription::MqttNotification};

/// A notification a [`Receiver`](crate::mqtt::Receiver) received: the message that carried it, the MQTT notification
/// message its payload holds, and the notification, `N`, read from the body of that.
///
/// The [`Message`] names the topic the broker published the notification to, the quality of service it was delivered
/// with, whether it was a retained message, and its user properties. The [`MqttNotification`] (NGSI-LD clause 7.2)
/// holds, as metadata, what the HTTP binding sends as header fields: the `Content-Type` of the body, the `Link` to its
/// `@context`, and an entry for each `receiverInfo` pair of the subscription.
#[derive(Debug, Clone)]
pub struct Delivered<N> {
    /// The message that carried the notification.
    message: Message,
    /// The MQTT notification message the payload holds.
    delivery: MqttNotification,
    /// The notification read from its body.
    notification: N,
}

impl<N> Delivered<N> {
    /// The notification `notification`, read from the body of `delivery`, the payload of `message`.
    pub(super) const fn new(message: Message, delivery: MqttNotification, notification: N) -> Delivered<N> {
        Delivered {
            message,
            delivery,
            notification,
        }
    }

    /// The message that carried the notification: its topic, quality of service, retain flag, user properties and
    /// payload.
    #[must_use]
    pub const fn message(&self) -> &Message {
        &self.message
    }

    /// The MQTT notification message the payload holds: the metadata standing for the header fields of the HTTP
    /// binding, among them the `Content-Type`, the `Link` and the `receiverInfo` entries, and the text of the
    /// notification.
    #[cfg_attr(
        feature = "notification-receiver",
        doc = "[`receiver::Delivered::delivery`](crate::receiver::Delivered::delivery) is its HTTP counterpart."
    )]
    #[must_use]
    pub const fn delivery(&self) -> &MqttNotification {
        &self.delivery
    }

    /// The notification.
    #[must_use]
    pub const fn notification(&self) -> &N {
        &self.notification
    }

    /// Takes the notification, leaving the message behind.
    #[must_use]
    pub fn into_notification(self) -> N {
        self.notification
    }
}
