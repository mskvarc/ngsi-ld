//! The notifications a receiver received, in the order they arrived.

use crate::{
    mqtt::{Delivered, ReceiveError},
    notification_queue,
};
use tokio::sync::mpsc::{Receiver as Queue, Sender};

/// What a receiver yields for each message it reads as a notification.
pub(super) type Received<N> = Result<Delivered<N>, ReceiveError>;

/// The notifications a [`Receiver`](crate::mqtt::Receiver) received, each a [`Delivered`] notification of the kind `N`
/// the receiver reads, or the [`ReceiveError`] of a message it could not read.
///
/// Every notification received waits in memory until it is taken: the receiver goes on receiving however slowly they
/// are taken, which keeps its connection to the server alive. Dropping the notifications stops the receiver: its
/// [`Serving`](crate::mqtt::Serving) future completes.
#[derive(Debug)]
pub struct Notifications<N> {
    /// The receiving end of the queue the receiver fills.
    queue: Queue<Received<N>>,
}

impl<N: Send> Notifications<N> {
    /// Waits for the next notification, in the order the receiver received them.
    ///
    /// Each item is the notification and the message that carried it, or the [`ReceiveError`] of a message the
    /// receiver could not read. Returns `None` once every notification the receiver received was taken and the
    /// receiver is gone: its serving future completed or was dropped.
    pub async fn next(&mut self) -> Option<Result<Delivered<N>, ReceiveError>> {
        self.queue.recv().await
    }
}

/// A queue of notifications holding as many as a channel holds: the sending end, for the receiver, and the
/// [`Notifications`] it fills.
pub(super) fn queue<N>() -> (Sender<Received<N>>, Notifications<N>) {
    let (sender, queue) = notification_queue::queue(None);
    (sender, Notifications { queue })
}
