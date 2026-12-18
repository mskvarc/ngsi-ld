//! The stop of a serving socket: a flag set once the future serving it is dropped, and the tasks of its connections,
//! which are not polled any more once it is set.

use pin_project_lite::pin_project;
use std::{
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll},
};

/// Whether the future serving a socket was dropped, shared with every task of its connections.
#[derive(Debug, Clone, Default)]
pub(super) struct Stop(Arc<AtomicBool>);

impl Stop {
    /// A guard that sets the flag once it is dropped, for the future serving the socket to own.
    pub(super) fn set_on_drop(&self) -> StopOnDrop {
        StopOnDrop(self.clone())
    }

    /// `task` as a task of a connection: polled while the flag is unset, and dropped unpolled once it is set.
    pub(super) fn guard<F: Future<Output = ()>>(&self, task: F) -> Guarded<F> {
        Guarded {
            stop: self.clone(),
            task: Some(task),
        }
    }

    /// Whether the flag is set.
    fn is_set(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Sets the flag of a [`Stop`] when dropped, whether the future that owns it completed or was aborted.
#[derive(Debug)]
pub(super) struct StopOnDrop(Stop);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.0.store(true, Ordering::Release);
    }
}

pin_project! {
    /// A task of a connection, polled only until `stop`, the flag of the socket the connection belongs to, is set:
    /// then the task is dropped unpolled, and the future completes.
    #[derive(Debug)]
    pub(super) struct Guarded<F> {
        stop: Stop,
        #[pin]
        task: Option<F>,
    }
}

impl<F: Future<Output = ()>> Future for Guarded<F> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let mut this = self.project();
        if this.stop.is_set() {
            this.task.set(None);
            return Poll::Ready(());
        }
        this.task.as_pin_mut().map_or(Poll::Ready(()), |task| task.poll(context))
    }
}

#[cfg(test)]
mod tests {
    use crate::listener::stop::Stop;
    use std::{
        future,
        pin::pin,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        task::{Context, Poll, Waker},
    };

    /// A task that counts its polls in `polls` and never completes.
    fn counting(polls: &Arc<AtomicUsize>) -> impl Future<Output = ()> + use<> {
        let polls = Arc::clone(polls);
        future::poll_fn(move |_| {
            polls.fetch_add(1, Ordering::SeqCst);
            Poll::Pending
        })
    }

    #[test]
    fn a_task_is_polled_while_the_stop_is_unset() {
        let (stop, polls) = (Stop::default(), Arc::new(AtomicUsize::new(0)));
        let _guard = stop.set_on_drop();
        let mut guarded = pin!(stop.guard(counting(&polls)));
        let mut context = Context::from_waker(Waker::noop());
        assert!(guarded.as_mut().poll(&mut context).is_pending());
        assert!(guarded.as_mut().poll(&mut context).is_pending());
        assert_eq!(polls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_task_is_dropped_unpolled_once_the_stop_is_set() {
        let (stop, polls) = (Stop::default(), Arc::new(AtomicUsize::new(0)));
        let mut guarded = pin!(stop.guard(counting(&polls)));
        drop(stop.set_on_drop());
        let mut context = Context::from_waker(Waker::noop());
        assert!(guarded.as_mut().poll(&mut context).is_ready());
        assert_eq!(polls.load(Ordering::SeqCst), 0);
        assert_eq!(Arc::strong_count(&polls), 1);
    }

    #[test]
    fn a_task_completes_with_the_task_it_guards() {
        let stop = Stop::default();
        let mut guarded = pin!(stop.guard(future::ready(())));
        assert!(guarded.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_ready());
    }
}
