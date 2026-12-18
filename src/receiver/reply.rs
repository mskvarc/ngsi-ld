//! How a listener answers a notification it read.

use http::StatusCode;
use std::time::Duration;

/// How a [`Listener`](crate::receiver::Listener) answers a notification it read: a status, with no body, given at once
/// or [`delayed`](Reply::delayed).
///
/// A receiver that took a notification answers with a success status; a notification answered otherwise, or not
/// answered in time, failed, which the notification parameters of the subscription report in their `status` and
/// `lastFailure` (NGSI-LD clause 5.2.14). A listener answers 204 No Content at once unless it is given its replies with
/// [`Listener::replies`](crate::receiver::Listener::replies).
///
/// ```
/// use http::StatusCode;
/// use ngsi_ld::receiver::Reply;
/// use std::time::Duration;
///
/// let failing = Reply::new(StatusCode::INTERNAL_SERVER_ERROR);
/// let late = Reply::new(StatusCode::NO_CONTENT).delayed(Duration::from_secs(5));
/// assert_eq!(late.status(), StatusCode::NO_CONTENT);
/// # let _ = failing;
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Reply {
    /// The status.
    status: StatusCode,
    /// How long the listener waits before it gives the reply.
    delay: Duration,
}

impl Reply {
    /// The reply of `status`, with no body, given at once.
    #[must_use]
    pub const fn new(status: StatusCode) -> Reply {
        Reply { status, delay: Duration::ZERO }
    }

    /// The reply given once `delay` has passed since the notification was queued: an answer that arrives late, or
    /// one a broker stops waiting for. The listener waits on the timer of the Tokio runtime it runs on, which must
    /// have its timer enabled, as `#[tokio::main]` and `#[tokio::test]` do.
    #[must_use]
    pub const fn delayed(mut self, delay: Duration) -> Reply {
        self.delay = delay;
        self
    }

    /// The status.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        self.status
    }

    /// How long the listener waits before it gives the reply.
    #[must_use]
    pub const fn delay(&self) -> Duration {
        self.delay
    }
}

/// The replies a listener gives in turn to the notifications it reads, the last one repeating; none answers 204 No
/// Content at once.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Replies(Vec<Reply>);

impl Replies {
    /// The replies `replies`, in turn.
    pub(super) fn new(replies: impl IntoIterator<Item = Reply>) -> Replies {
        Replies(replies.into_iter().collect())
    }

    /// The reply to the notification read `read`-th, the first being 0.
    pub(super) fn to(&self, read: usize) -> Reply {
        self.0
            .get(read)
            .or_else(|| self.0.last())
            .copied()
            .unwrap_or(Reply::new(StatusCode::NO_CONTENT))
    }
}

#[cfg(test)]
mod tests {
    use crate::receiver::{Reply, reply::Replies};
    use http::StatusCode;
    use pretty_assertions::assert_eq;

    #[test]
    fn no_replies_answer_every_notification_with_204_at_once() {
        let replies = Replies::default();
        for read in [0, 1, 7] {
            assert_eq!(replies.to(read), Reply::new(StatusCode::NO_CONTENT), "{read}");
        }
    }

    #[test]
    fn replies_are_given_in_turn_and_the_last_one_repeats() {
        let replies = Replies::new([Reply::new(StatusCode::INTERNAL_SERVER_ERROR), Reply::new(StatusCode::OK)]);
        let statuses: Vec<StatusCode> = (0..4).map(|read| replies.to(read).status()).collect();
        assert_eq!(statuses, [StatusCode::INTERNAL_SERVER_ERROR, StatusCode::OK, StatusCode::OK, StatusCode::OK]);
    }
}
