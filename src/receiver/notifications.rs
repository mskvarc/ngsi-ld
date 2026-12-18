//! The notifications a listener received, in the order it received them.

use crate::receiver::{Delivered, ReceiveError};
use tokio::sync::mpsc::{self, Receiver, Sender};

/// How many received notifications wait to be taken before the listener holds back its answers.
const CAPACITY: usize = 16;

/// What a listener yields for each request it reads as a notification.
pub(super) type Received<N> = Result<Delivered<N>, ReceiveError>;

/// The notifications a [`Listener`](crate::receiver::Listener) received, each a [`Delivered`] notification of the
/// kind `N` the listener reads, or the [`ReceiveError`] of a request it could not read.
///
/// Up to 16 notifications wait to be taken. Once that many wait, the listener holds back its answer to the next
/// notification until one is taken, so a broker that waits for each answer slows down to the pace of the receiver.
/// Dropping the notifications stops the listener: its [`Serving`](crate::receiver::Serving) future completes.
#[derive(Debug)]
pub struct Notifications<N> {
    /// The receiving end of the queue the listener fills.
    receiver: Receiver<Received<N>>,
}

impl<N: Send> Notifications<N> {
    /// Waits for the next notification, in the order the listener received them.
    ///
    /// Each item is the notification and the request that carried it, or the [`ReceiveError`] of a request the
    /// listener answered with 400 because it could not read it. Returns `None` once every notification the listener
    /// received was taken and the listener is gone: dropped, or its serving future dropped.
    pub async fn next(&mut self) -> Option<Result<Delivered<N>, ReceiveError>> {
        self.receiver.recv().await
    }
}

/// A queue of notifications: the sending end, for the listener, and the [`Notifications`] it fills.
pub(super) fn queue<N>() -> (Sender<Received<N>>, Notifications<N>) {
    let (sender, receiver) = mpsc::channel(CAPACITY);
    (sender, Notifications { receiver })
}
