//! The future serving the transport of a receiver.

use std::{
    pin::Pin,
    task::{Context, Poll},
};

/// The future serving the transport of a [`Receiver`](crate::mqtt::Receiver): it receives each message, reads it and
/// queues what it read, until the [`Notifications`](crate::mqtt::Notifications) it fills are dropped. `E` is the
/// error of the transport.
///
/// It owns the transport: dropping it, or aborting the task that runs it, drops the transport and its connection, and
/// the notifications end with those queued by then. It needs no runtime of its own; it runs where the transport's
/// futures run, which for a transport over `rumqttc` is a Tokio runtime with IO and the timer enabled.
///
/// # Errors
///
/// Completes with the error of the transport when it could not receive a message: its connection failed, or the server
/// delivered a packet the transport cannot read as a message. The notifications then end with those queued by then.
#[derive(derive_more::Debug)]
#[must_use = "a receiver receives nothing until the future serving it is polled"]
pub struct Serving<E>(#[debug(skip)] Pin<Box<dyn Future<Output = Result<(), E>> + Send>>);

impl<E> Serving<E> {
    /// The future `serving`.
    pub(super) fn new(serving: impl Future<Output = Result<(), E>> + Send + 'static) -> Serving<E> {
        Serving(Box::pin(serving))
    }
}

impl<E> Future for Serving<E> {
    type Output = Result<(), E>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<(), E>> {
        self.get_mut().0.as_mut().poll(context)
    }
}
