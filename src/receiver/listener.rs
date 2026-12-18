//! A listener: the socket a broker sends notifications to, read as one kind of notification.

use crate::{
    listener::Socket,
    model::{Entity, FeatureCollection, Lossless, Output, Projected, SimplifiedEntity},
    receiver::{ListenerError, Notifications, ReceiveError, Reply, Serving, courier::Courier, notifications::queue, reply::Replies},
    registration::CSourceNotification,
    shareable::shareable,
    snapshot::SnapshotNotification,
    subscription::Notification,
};
use std::{
    net::{SocketAddr, TcpListener},
    num::NonZeroUsize,
    sync::Arc,
};
use url::Url;

/// A notification of entities in the normalized or concise representation that a projection may have reduced.
type ProjectedNotification = Notification<Vec<Entity<Output, Projected>>>;

/// A socket that a broker sends notifications to (NGSI-LD clause 6.3.8).
///
/// [`Listener::bind`] binds the socket, or `Listener::try_from` takes over a [`TcpListener`] already bound and
/// listening, such as one a test answered itself until the listener takes over, and keeps its port.
/// [`Listener::url`] is the URI to give as the notification endpoint (clause 5.2.15). A method then reads each
/// notification as one kind of notification the crate reads, and returns the [`Serving`] future, which serves the
/// socket, with the [`Notifications`] it fills. The kind follows from the subscription, which says the representation
/// (`format`), the media type (`endpoint.accept`) and the projection (`pick`, `omit`) of the entities it notifies
/// (clauses 5.2.14 and 5.3.1):
///
/// - [`Listener::entities`] and [`Listener::simplified`] read the entities of a subscription in the normalized or
///   concise representation, or in the simplified one;
/// - [`Listener::projected`] and [`Listener::projected_simplified`] read them when a `pick` or `omit` may remove their
///   `id` or `type`;
/// - [`Listener::geo_json`] and [`Listener::geo_json_simplified`] read the `FeatureCollection` of a subscription whose
///   endpoint accepts `application/geo+json`;
/// - [`Listener::registrations`] reads the notifications of a subscription to context source registrations (clause
///   5.3.2), and [`Listener::snapshots`] those a snapshot sends (clause 5.3.4).
///
/// The listener answers every path, so one listener serves the notification endpoints named under several paths of its
/// URL, which the [URI](crate::http::NotificationDelivery::uri) of each delivery tells apart. It answers over HTTP/1.1
/// and, to a client that starts with it, HTTP/2, as the HTTP binding of notifications says (clause 6.3.8):
///
/// - a `POST` it reads is answered once the notification is queued, which waits for room only under a
///   [`capacity`](Listener::capacity), with 204 No Content at once, or with the replies [`Listener::replies`] gives it;
/// - a `POST` it cannot read, because it is not a notification request or its body is not a notification of the kind
///   it reads, is answered with 400 and a `BadRequestData` problem (Table 6.3.2-1), and its [`ReceiveError`] is
///   queued;
/// - any other method is answered with 405 Method Not Allowed, and nothing is queued;
/// - a body over 16 MiB is answered with 413 Payload Too Large, and nothing is queued.
///
/// ```
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() -> anyhow::Result<()> {
/// use ngsi_ld::{model::Lossless, receiver::Listener, subscription::Endpoint};
/// use std::net::SocketAddr;
///
/// let listener = Listener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))?;
/// let endpoint = Endpoint::builder(listener.url().clone()).build()?;
/// assert_eq!(endpoint.uri().host_str(), Some("127.0.0.1"));
/// let (serving, notifications) = listener.entities(Lossless::Normalized);
/// let serving = tokio::spawn(serving);
///
/// // The subscription that names `endpoint` is created here, and `notifications` read.
/// drop(notifications);
/// serving.await??;
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
pub struct Listener {
    /// The bound socket.
    socket: Socket,
    /// The notification endpoint URI naming the address the socket is bound to.
    url: Url,
    /// The replies to the notifications it reads, in turn.
    replies: Replies,
    /// How many notifications wait to be taken before it holds back its answers; none holds them back.
    capacity: Option<NonZeroUsize>,
}

impl Listener {
    /// Binds a listener to `address`; port 0 asks the system for a free port, which
    /// [`local_addr`](Listener::local_addr) reads back.
    ///
    /// # Errors
    ///
    /// Returns [`ListenerError::Bind`] when the socket cannot be bound to `address`, and [`ListenerError::Url`] when
    /// the address it is bound to names no URL.
    pub fn bind(address: SocketAddr) -> Result<Listener, ListenerError> {
        Socket::bind(address)
            .map_err(|source| ListenerError::Bind { address, source })
            .and_then(Listener::on)
    }

    /// The listener on `socket`.
    fn on(socket: Socket) -> Result<Listener, ListenerError> {
        let url = socket.url("/").map_err(|source| ListenerError::Url {
            address: socket.local_addr(),
            source,
        })?;
        Ok(Listener {
            socket,
            url,
            replies: Replies::default(),
            capacity: None,
        })
    }

    /// The address the listener is bound to, for a notification endpoint URI that names it by another host, such as
    /// the one under which a broker in a container reaches it.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.socket.local_addr()
    }

    /// The notification endpoint URI naming the address the listener is bound to, `http://{address}/`: the `uri` of
    /// the subscription's or the snapshot's notification endpoint (clause 5.2.15).
    #[must_use]
    pub const fn url(&self) -> &Url {
        &self.url
    }

    /// Answers the notifications the listener reads with `replies` in turn, the last one repeating, instead of 204 No
    /// Content at once. Every notification read is queued, whatever its reply, as soon as it is read; a request the
    /// listener cannot read takes no reply.
    #[must_use]
    pub fn replies(mut self, replies: impl IntoIterator<Item = Reply>) -> Listener {
        self.replies = Replies::new(replies);
        self
    }

    /// Holds back the answer to a notification once `capacity` notifications wait to be taken, until one is taken, so a
    /// broker that waits for each answer slows down to the pace of the receiver. Without a capacity every notification
    /// waits in memory until it is taken, and is answered at once.
    #[must_use]
    pub const fn capacity(mut self, capacity: NonZeroUsize) -> Listener {
        self.capacity = Some(capacity);
        self
    }

    /// Reads the notifications of a subscription to entities in the normalized or concise representation `form`, the
    /// subscription's `notification.format` (clause 5.2.14), and returns the future serving the socket with the
    /// notifications it fills.
    pub fn entities(self, form: Lossless) -> (Serving, Notifications<Notification<Vec<Entity<Output>>>>) {
        self.reading(move |text| Notification::<Vec<Entity<Output>>>::parse(text, form).map_err(ReceiveError::Notification))
    }

    /// Reads the notifications of a subscription to entities in the simplified representation, the subscription's
    /// `notification.format` `keyValues` (clauses 4.5.4 and 5.2.14), and returns the future serving the socket with
    /// the notifications it fills.
    pub fn simplified(self) -> (Serving, Notifications<Notification<Vec<SimplifiedEntity>>>) {
        self.reading(|text| Notification::<Vec<SimplifiedEntity>>::parse(text).map_err(ReceiveError::Notification))
    }

    /// Reads the notifications of a subscription to entities in the normalized or concise representation `form` whose
    /// `pick` or `omit` may remove the `id` or the `type` of an entity (NGSI-LD Table 6.4.3.2-1), and returns the
    /// future serving the socket with the notifications it fills.
    pub fn projected(self, form: Lossless) -> (Serving, Notifications<ProjectedNotification>) {
        self.reading(move |text| ProjectedNotification::parse(text, form).map_err(ReceiveError::Notification))
    }

    /// Reads the notifications of a subscription to entities in the simplified representation whose `pick` or `omit`
    /// may remove the `id` or the `type` of an entity (NGSI-LD Table 6.4.3.2-1), and returns the future serving the
    /// socket with the notifications it fills.
    pub fn projected_simplified(self) -> (Serving, Notifications<Notification<Vec<SimplifiedEntity<Projected>>>>) {
        self.reading(|text| Notification::<Vec<SimplifiedEntity<Projected>>>::parse(text).map_err(ReceiveError::Notification))
    }

    /// Reads the notifications of a subscription to entities in the normalized or concise representation `form` whose
    /// endpoint accepts `application/geo+json`, whose `data` is a `FeatureCollection` (clauses 4.5.16 and 5.3.1), and
    /// returns the future serving the socket with the notifications it fills.
    pub fn geo_json(self, form: Lossless) -> (Serving, Notifications<Notification<FeatureCollection<Entity<Output>>>>) {
        self.reading(move |text| Notification::<FeatureCollection<Entity<Output>>>::parse(text, form).map_err(ReceiveError::Notification))
    }

    /// Reads the notifications of a subscription to entities in the simplified representation whose endpoint accepts
    /// `application/geo+json`, whose `data` is a `FeatureCollection` (clauses 4.5.16 and 5.3.1), and returns the future
    /// serving the socket with the notifications it fills.
    pub fn geo_json_simplified(self) -> (Serving, Notifications<Notification<FeatureCollection<SimplifiedEntity>>>) {
        self.reading(|text| Notification::<FeatureCollection<SimplifiedEntity>>::parse(text).map_err(ReceiveError::Notification))
    }

    /// Reads the context source notifications of a subscription to context source registrations (clause 5.3.2), and
    /// returns the future serving the socket with the notifications it fills.
    pub fn registrations(self) -> (Serving, Notifications<CSourceNotification>) {
        self.reading(|text| CSourceNotification::parse(text).map_err(ReceiveError::CSourceNotification))
    }

    /// Reads the notifications a snapshot sends to its endpoint when its status changes (clauses 5.3.4 and 5.16.6),
    /// and returns the future serving the socket with the notifications it fills.
    pub fn snapshots(self) -> (Serving, Notifications<SnapshotNotification>) {
        self.reading(|text| SnapshotNotification::parse(text).map_err(ReceiveError::SnapshotNotification))
    }

    /// Reads each notification with `parse`, and returns the future serving the socket with the notifications it
    /// fills.
    fn reading<N, F>(self, parse: F) -> (Serving, Notifications<N>)
    where
        N: Send + 'static,
        F: Fn(&str) -> Result<N, ReceiveError> + Send + Sync + 'static,
    {
        let Listener { socket, replies, capacity, .. } = self;
        let (sender, notifications) = queue(capacity);
        let courier = Arc::new(Courier::new(sender, parse, replies));
        let watched = Arc::clone(&courier);
        let serving = Serving::new(async move {
            socket
                .serve(courier, async move { watched.closed().await })
                .await
                .map_err(ListenerError::Accept)
        });
        (serving, notifications)
    }
}

impl TryFrom<TcpListener> for Listener {
    type Error = ListenerError;

    /// Takes over `listener`, a socket already bound and listening, as a listener on its address, and sets it to
    /// non-blocking mode. Connections the socket queued before are served once the listener serves.
    ///
    /// # Errors
    ///
    /// Returns [`ListenerError::Socket`] when the socket cannot be set to non-blocking mode, or its address cannot be
    /// read, and [`ListenerError::Url`] when its address names no URL.
    fn try_from(listener: TcpListener) -> Result<Listener, ListenerError> {
        Socket::adopt(listener).map_err(ListenerError::Socket).and_then(Listener::on)
    }
}

/// A listener is sent to the task that serves it, and shared between threads before.
const _: () = shareable::<Listener>();
