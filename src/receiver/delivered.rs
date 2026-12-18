//! A notification as it was delivered: the request that carried it, and the notification read from its body.

use crate::http::NotificationDelivery;

/// A notification a [`Listener`](crate::receiver::Listener) received: what the request carried besides the
/// notification, and the notification, `N`, read from its body.
///
/// The request is a [`NotificationDelivery`] (NGSI-LD clause 6.3.8): it names the URI it was sent to, the tenant of the
/// subscription (`NGSILD-Tenant`, clause 6.3.14), the `@context` of an `application/json` body (`Link`), and every
/// header field, among them the headers the subscription's `receiverInfo` asked for.
#[derive(Debug, Clone)]
pub struct Delivered<N> {
    /// The request that carried the notification.
    delivery: NotificationDelivery,
    /// The notification read from its body.
    notification: N,
}

impl<N> Delivered<N> {
    /// The notification `notification`, read from the body of `delivery`.
    pub(super) const fn new(delivery: NotificationDelivery, notification: N) -> Delivered<N> {
        Delivered { delivery, notification }
    }

    /// The request that carried the notification: the URI it was sent to, its tenant, the `@context` its `Link` header
    /// names and its header fields.
    #[must_use]
    pub const fn delivery(&self) -> &NotificationDelivery {
        &self.delivery
    }

    /// The notification.
    #[must_use]
    pub const fn notification(&self) -> &N {
        &self.notification
    }

    /// Takes the notification, leaving the request behind.
    #[must_use]
    pub fn into_notification(self) -> N {
        self.notification
    }
}
