//! The future serving the socket of a listener.

use crate::receiver::ListenerError;
use std::{
    pin::Pin,
    task::{Context, Poll},
};

/// The future serving the socket of a [`Listener`](crate::receiver::Listener), which completes with `Ok(())` once the
/// [`Notifications`](crate::receiver::Notifications) it fills are dropped.
///
/// It runs on a Tokio runtime with IO enabled. It owns the socket and every connection: dropping it, or aborting the
/// task that runs it, closes them all, and no code of the listener runs on a later poll: the notifications end with
/// those queued by then. A request another worker thread is handling at that moment may still be answered, and its
/// notification queued. A connection that fails, such as one the broker broke off, concerns that connection alone.
///
/// An accept that fails is read by its error number on Unix, where accept(2) gives the number a meaning of its own,
/// and otherwise by its [`io::ErrorKind`](std::io::ErrorKind):
///
/// - one that fails for the connection being accepted alone is skipped: `EPROTO`, `ENOPROTOOPT`, `EHOSTDOWN` or
///   `EOPNOTSUPP`, on Linux and Android also `ENONET`, `ENOSR`, `ESOCKTNOSUPPORT` or `EPROTONOSUPPORT`, or an error of
///   the kind `ConnectionAborted`, `ConnectionRefused`, `ConnectionReset`, `HostUnreachable`, `Interrupted`,
///   `NetworkDown`, `NetworkUnreachable`, `PermissionDenied` or `TimedOut`; once more than 64 accepts in a row have
///   failed so, the listener yields to the runtime before each further accept, until an accept succeeds;
/// - one on a socket that is not listening or is no open socket, or whose address argument is not writable, ends
///   serving: `EINVAL`, `EBADF`, `ENOTSOCK` or `EFAULT`, or an error of the kind `InvalidInput` or `Unsupported`;
/// - any other, such as one for want of file descriptors (`EMFILE`, `ENFILE`), buffers or memory, is tried again once
///   one of the listener's connections has ended, and ends serving when none is open.
///
/// # Errors
///
/// Completes with [`ListenerError::Accept`] when the runtime cannot register the socket, with the error of an accept
/// that ends serving, and with the error of an accept that is tried again once a connection has ended while no
/// connection is open.
///
/// # Panics
///
/// Panics when it is polled outside a Tokio runtime with IO enabled, and when it gives a
/// [delayed](crate::receiver::Reply::delayed) reply on a runtime whose timer is disabled.
#[derive(derive_more::Debug)]
#[must_use = "a listener answers nothing until the future serving it is polled"]
pub struct Serving(#[debug(skip)] Pin<Box<dyn Future<Output = Result<(), ListenerError>> + Send>>);

impl Serving {
    /// The future `serving`.
    pub(super) fn new(serving: impl Future<Output = Result<(), ListenerError>> + Send + 'static) -> Serving {
        Serving(Box::pin(serving))
    }
}

impl Future for Serving {
    type Output = Result<(), ListenerError>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<(), ListenerError>> {
        self.get_mut().0.as_mut().poll(context)
    }
}
