//! Why a notification could not be received, and why a listener could not listen.

use crate::{http::DeliveryError, model::DocumentError, registration, snapshot, subscription::ReadErrorKind};
use std::{convert::Infallible, io, net::SocketAddr};

/// Why a request a [`Listener`](crate::receiver::Listener) received is not a notification it can read.
///
/// The listener answers such a request with 400 and a `BadRequestData` problem (NGSI-LD Table 6.3.2-1), and yields
/// the error from [`Notifications::next`](crate::receiver::Notifications::next). Each document variant holds the error
/// of the reader of one kind of notification.
///
/// The enum is `#[non_exhaustive]`: a kind of notification the specification adds brings its own reader error.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ReceiveError {
    /// The request is not a notification request the HTTP binding defines (clause 6.3.8): it has no `Content-Type`
    /// of a notification, a `Link` or `NGSILD-Tenant` header that cannot be read, or a body that is not UTF-8 text.
    #[error("the request is not a notification request")]
    Delivery(#[source] DeliveryError),
    /// The body is not a notification of entities in the representation, the projection and the media type the
    /// listener reads (clause 5.3.1).
    #[error("the notification cannot be read")]
    Notification(#[source] DocumentError<ReadErrorKind<Infallible>>),
    /// The body is not a context source notification (clause 5.3.2).
    #[error("the context source notification cannot be read")]
    CSourceNotification(#[source] DocumentError<ReadErrorKind<registration::Problem>>),
    /// The body is not a snapshot notification (clause 5.3.4).
    #[error("the snapshot notification cannot be read")]
    SnapshotNotification(#[source] DocumentError<ReadErrorKind<snapshot::Problem>>),
}

/// Why a [`Listener`](crate::receiver::Listener) could not be bound or take over a socket, or stopped serving.
///
/// The enum is `#[non_exhaustive]`: a listener that grows new settings brings new ways to fail.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ListenerError {
    /// The socket could not be bound to the address, or its address could not be read back.
    #[error("the listener cannot listen on {address}")]
    Bind {
        /// The address asked for.
        address: SocketAddr,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// The socket the listener was given cannot be served: it cannot be set to non-blocking mode, or its address cannot
    /// be read.
    #[error("the socket the listener was given cannot be served")]
    Socket(#[source] io::Error),
    /// The address the listener is bound to names no URL, as an IPv6 address with a zone index does.
    #[error("the address {address} of the listener names no URL")]
    Url {
        /// The address the listener is bound to.
        address: SocketAddr,
        /// Why.
        #[source]
        source: url::ParseError,
    },
    /// The runtime could not register the socket, or an accept failed and the listener stopped serving: the socket is
    /// not listening or is no open socket (`EINVAL`, `EBADF`, `ENOTSOCK`), the address argument of the accept is not
    /// writable (`EFAULT`), the error is of the kind `InvalidInput` or `Unsupported`, or the accept failed for another
    /// reason than the connection being accepted, such as a want of file descriptors (`EMFILE`, `ENFILE`), while no
    /// connection was open to free what it lacked.
    #[error("the listener can no longer accept connections")]
    Accept(#[source] io::Error),
}
