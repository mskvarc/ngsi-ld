//! The queue between a receiver of notifications and the notifications it fills.

use std::num::NonZeroUsize;
use tokio::sync::{
    Semaphore,
    mpsc::{self, Receiver, Sender},
};

/// A queue holding up to `capacity` items, or as many as a channel holds without one: its sending end, for the
/// receiver, and its receiving end, for the notifications.
pub(crate) fn queue<T>(capacity: Option<NonZeroUsize>) -> (Sender<T>, Receiver<T>) {
    let capacity = capacity.map_or(Semaphore::MAX_PERMITS, |capacity| capacity.get().min(Semaphore::MAX_PERMITS));
    mpsc::channel(capacity)
}
