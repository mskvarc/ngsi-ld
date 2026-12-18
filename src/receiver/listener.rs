//! A listener: the socket a broker sends notifications to, read as one kind of notification.

use crate::{
    listener::Socket,
    model::{Entity, Lossless, Output, SimplifiedEntity},
    receiver::{ListenerError, Notifications, ReceiveError, courier::Courier, notifications::queue},
    registration::CSourceNotification,
    shareable::shareable,
    snapshot::SnapshotNotification,
    subscription::Notification,
};
use std::{io, net::SocketAddr, pin::Pin, sync::Arc};
use url::Url;

/// A courier whose kind of notification is erased: what serves the socket of a listener.
trait Serve: Send + Sync {
    /// Serves `socket` with the courier until nobody takes its notifications any more.
    fn serve(self: Arc<Self>, socket: Socket) -> Pin<Box<dyn Future<Output = io::Result<()>> + Send>>;
}

impl<N, F> Serve for Courier<N, F>
where
    N: Send + 'static,
    F: Fn(&str) -> Result<N, ReceiveError> + Send + Sync + 'static,
{
    fn serve(self: Arc<Self>, socket: Socket) -> Pin<Box<dyn Future<Output = io::Result<()>> + Send>> {
        let watched = Arc::clone(&self);
        Box::pin(socket.serve(self, async move { watched.closed().await }))
    }
}

/// A socket that a broker sends notifications to, each read as the kind of notification the listener was opened for
/// and yielded by the [`Notifications`] it was opened with.
///
/// A constructor opens a listener for each kind of notification the crate reads: [`Listener::entities`] and
/// [`Listener::simplified`] for the notifications of a subscription to entities (NGSI-LD clause 5.3.1),
/// [`Listener::registrations`] for those of a subscription to context source registrations (clause 5.3.2), and
/// [`Listener::snapshots`] for those a snapshot sends (clause 5.3.4). [`Listener::url`] is the URI to give as the
/// notification endpoint (clause 5.2.15), and [`Listener::serve`] serves the socket.
///
/// The listener answers every path, over HTTP/1.1 and, to a client that starts with it, HTTP/2, as the HTTP binding
/// of notifications says (clause 6.3.8):
///
/// - a `POST` it reads is answered with 204 No Content once the notification is queued;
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
/// let (listener, notifications) =
///     Listener::entities(SocketAddr::from(([127, 0, 0, 1], 0)), Lossless::Normalized).await?;
/// let endpoint = Endpoint::builder(listener.url().clone()).build()?;
/// assert_eq!(endpoint.uri().host_str(), Some("127.0.0.1"));
/// let serving = tokio::spawn(listener.serve());
///
/// // The subscription that names `endpoint` is created here, and `notifications` read.
/// drop(notifications);
/// serving.await??;
/// # Ok(())
/// # }
/// ```
#[derive(derive_more::Debug)]
pub struct Listener {
    /// The bound socket.
    socket: Socket,
    /// The notification endpoint URI naming the address the socket is bound to.
    url: Url,
    /// Reads each request as the kind of notification the listener was opened for.
    #[debug(skip)]
    courier: Arc<dyn Serve>,
}

impl Listener {
    /// Opens a listener on `address` reading the notifications of a subscription to entities in the normalized or
    /// concise representation `form`, the subscription's `notification.format` (clause 5.2.14).
    ///
    /// # Errors
    ///
    /// Returns [`ListenerError::Bind`] when the socket cannot be bound to `address`, and [`ListenerError::Url`] when
    /// the address it is bound to names no URL.
    pub async fn entities(address: SocketAddr, form: Lossless) -> Result<(Listener, Notifications<Notification<Vec<Entity<Output>>>>), ListenerError> {
        Listener::open(address, move |text| {
            Notification::<Vec<Entity<Output>>>::parse(text, form).map_err(ReceiveError::Notification)
        })
        .await
    }

    /// Opens a listener on `address` reading the notifications of a subscription to entities in the simplified
    /// representation, the subscription's `notification.format` `keyValues` (clauses 4.5.4 and 5.2.14).
    ///
    /// # Errors
    ///
    /// Returns [`ListenerError::Bind`] when the socket cannot be bound to `address`, and [`ListenerError::Url`] when
    /// the address it is bound to names no URL.
    pub async fn simplified(address: SocketAddr) -> Result<(Listener, Notifications<Notification<Vec<SimplifiedEntity>>>), ListenerError> {
        Listener::open(address, |text| {
            Notification::<Vec<SimplifiedEntity>>::parse(text).map_err(ReceiveError::Notification)
        })
        .await
    }

    /// Opens a listener on `address` reading the context source notifications of a subscription to context source
    /// registrations (clause 5.3.2).
    ///
    /// # Errors
    ///
    /// Returns [`ListenerError::Bind`] when the socket cannot be bound to `address`, and [`ListenerError::Url`] when
    /// the address it is bound to names no URL.
    pub async fn registrations(address: SocketAddr) -> Result<(Listener, Notifications<CSourceNotification>), ListenerError> {
        Listener::open(address, |text| CSourceNotification::parse(text).map_err(ReceiveError::CSourceNotification)).await
    }

    /// Opens a listener on `address` reading the notifications a snapshot sends to its endpoint when its status
    /// changes (clauses 5.3.4 and 5.16.6).
    ///
    /// # Errors
    ///
    /// Returns [`ListenerError::Bind`] when the socket cannot be bound to `address`, and [`ListenerError::Url`] when
    /// the address it is bound to names no URL.
    pub async fn snapshots(address: SocketAddr) -> Result<(Listener, Notifications<SnapshotNotification>), ListenerError> {
        Listener::open(address, |text| SnapshotNotification::parse(text).map_err(ReceiveError::SnapshotNotification)).await
    }

    /// Opens a listener on `address` reading each notification with `parse`.
    async fn open<N, F>(address: SocketAddr, parse: F) -> Result<(Listener, Notifications<N>), ListenerError>
    where
        N: Send + 'static,
        F: Fn(&str) -> Result<N, ReceiveError> + Send + Sync + 'static,
    {
        let socket = Socket::bind(address).await.map_err(|source| ListenerError::Bind { address, source })?;
        let local_addr = socket.local_addr();
        let url = socket.url("/").map_err(|source| ListenerError::Url { address: local_addr, source })?;
        let (sender, notifications) = queue();
        let courier = Arc::new(Courier::new(sender, parse));
        Ok((Listener { socket, url, courier }, notifications))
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

    /// Serves the socket until the [`Notifications`] the listener was opened with are dropped, then completes with
    /// `Ok(())`.
    ///
    /// The future owns the socket and every connection: dropping it, or aborting the task that runs it, closes them
    /// all, and no code of the listener runs on a later poll: the notifications end with those queued by then. A
    /// request another worker thread is handling at that moment may still be answered, and its notification queued. A
    /// connection that fails, such as one the broker broke off, concerns that connection alone.
    ///
    /// An accept that fails is read by its error number on Unix, where accept(2) gives the number a meaning of its
    /// own, and otherwise by its [`io::ErrorKind`]:
    ///
    /// - one that fails for the connection being accepted alone is skipped: `EPROTO`, `ENOPROTOOPT`, `EHOSTDOWN` or
    ///   `EOPNOTSUPP`, on Linux and Android also `ENONET`, `ENOSR`, `ESOCKTNOSUPPORT` or `EPROTONOSUPPORT`, or an error
    ///   of the kind `ConnectionAborted`, `ConnectionRefused`, `ConnectionReset`, `HostUnreachable`, `Interrupted`,
    ///   `NetworkDown`, `NetworkUnreachable`, `PermissionDenied` or `TimedOut`; once more than 64 accepts in a row
    ///   have failed so, the listener yields to the runtime before each further accept, until an accept succeeds;
    /// - one on a socket that is not listening or is no open socket, or whose address argument is not writable, ends
    ///   serving: `EINVAL`, `EBADF`, `ENOTSOCK` or `EFAULT`, or an error of the kind `InvalidInput` or `Unsupported`;
    /// - any other, such as one for want of file descriptors (`EMFILE`, `ENFILE`), buffers or memory, is tried again
    ///   once one of the listener's connections has ended, and ends serving when none is open.
    ///
    /// # Errors
    ///
    /// Returns [`ListenerError::Accept`] with the error of an accept that ends serving, and with the error of an accept
    /// that is tried again once a connection has ended while no connection is open.
    pub async fn serve(self) -> Result<(), ListenerError> {
        self.courier.serve(self.socket).await.map_err(ListenerError::Accept)
    }
}

/// A listener is sent to the task that serves it, and shared between threads before.
const _: () = shareable::<Listener>();
