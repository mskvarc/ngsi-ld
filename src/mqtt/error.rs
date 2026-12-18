//! Why a message could not be read as a notification, and why a receiver could not subscribe.

use crate::{model::DocumentError, mqtt::TopicFilter, registration, subscription::ReadErrorKind};
use std::{convert::Infallible, str::Utf8Error};

/// Why a message a [`Receiver`](crate::mqtt::Receiver) received is not a notification it can read.
///
/// The receiver yields the error from [`Notifications::next`](crate::mqtt::Notifications::next) and goes on with the
/// next message. Each document variant holds the error of the reader of one kind of notification.
///
/// The enum is `#[non_exhaustive]`: a kind of notification the specification adds brings its own reader error.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ReceiveError {
    /// The payload of the message is not UTF-8 text.
    #[error("the payload of the message is not UTF-8 text")]
    Payload(#[source] Utf8Error),
    /// The payload is not an MQTT notification message, a JSON object of `metadata` and `body` whose `Content-Type`
    /// is `application/json` or `application/ld+json` (NGSI-LD clause 7.2).
    #[error("the payload of the message is not an MQTT notification message")]
    Delivery(#[source] DocumentError<ReadErrorKind<Infallible>>),
    /// The body is not a notification of entities in the representation and the projection the receiver reads
    /// (clause 5.3.1).
    #[error("the notification cannot be read")]
    Notification(#[source] DocumentError<ReadErrorKind<Infallible>>),
    /// The body is not a context source notification (clause 5.3.2).
    #[error("the context source notification cannot be read")]
    CSourceNotification(#[source] DocumentError<ReadErrorKind<registration::Problem>>),
}

/// Why a [`Receiver`](crate::mqtt::Receiver) could not subscribe to a topic filter.
///
/// The enum is `#[non_exhaustive]`: a transport that grows new ways to subscribe brings new ways to fail.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SubscribeError<E> {
    /// The transport could not subscribe: its connection to the server failed.
    #[error("the transport could not subscribe")]
    Transport(#[source] E),
    /// The server refused the subscription.
    #[error("the MQTT server refused the subscription to {filter}")]
    Refused {
        /// The topic filter of the subscription.
        filter: TopicFilter,
    },
}
