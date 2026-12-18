//! What answers the requests a listener receives: it reads each as a notification, queues what it read, and answers
//! the broker.

use crate::{
    http::{NotificationDelivery, response::problem_response},
    listener::{Responder, empty_response},
    model::{ErrorType, ProblemDetails},
    receiver::{Delivered, ReceiveError, notifications::Received, reply::Replies},
};
use bytes::Bytes;
use headers::{Allow, HeaderMapExt};
use http::{Method, Request, Response, StatusCode};
use std::{
    error::Error,
    iter,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};
use tokio::{sync::mpsc::Sender, time};

/// Reads the requests a listener receives as notifications of the kind `N`, with `parse`, queues them, and replies.
pub(super) struct Courier<N, F> {
    /// The sending end of the queue the listener's notifications are taken from.
    sender: Sender<Received<N>>,
    /// Parses the body of a delivery as a notification of the kind `N`.
    parse: F,
    /// The replies to the notifications read, in turn.
    replies: Replies,
    /// How many notifications were read.
    read: AtomicUsize,
}

impl<N, F> Courier<N, F> {
    /// A courier parsing each notification with `parse`, queuing it with `sender` and answering it with `replies` in
    /// turn.
    pub(super) const fn new(sender: Sender<Received<N>>, parse: F, replies: Replies) -> Courier<N, F> {
        Courier {
            sender,
            parse,
            replies,
            read: AtomicUsize::new(0),
        }
    }
}

impl<N: Send, F: Sync> Courier<N, F> {
    /// Completes once nobody takes the notifications any more.
    pub(super) async fn closed(&self) {
        self.sender.closed().await;
    }
}

impl<N, F> Courier<N, F>
where
    F: Fn(&str) -> Result<N, ReceiveError>,
{
    /// Reads `request` as a notification request whose body is a notification of the kind `N` (clause 6.3.8).
    fn read(&self, request: Request<Bytes>) -> Received<N> {
        let delivery = NotificationDelivery::read(request).map_err(ReceiveError::Delivery)?;
        let notification = (self.parse)(delivery.text().map_err(ReceiveError::Delivery)?)?;
        Ok(Delivered::new(delivery, notification))
    }
}

impl<N, F> Responder for Courier<N, F>
where
    N: Send + 'static,
    F: Fn(&str) -> Result<N, ReceiveError> + Send + Sync + 'static,
{
    /// Answers a notification request once what was read from it is queued: with the next of the replies when it was
    /// read, once its delay has passed, and with 400 and a `BadRequestData` problem when it was not. A request that is
    /// not a `POST` carries no notification (clause 6.3.8) and is answered with 405, without being queued.
    async fn answer(&self, request: Request<Bytes>) -> Response<Bytes> {
        if request.method() != Method::POST {
            return not_allowed();
        }
        let received = self.read(request);
        let (response, delay) = match &received {
            Ok(_) => {
                let reply = self.replies.to(self.read.fetch_add(1, Ordering::Relaxed));
                (empty_response(reply.status()), reply.delay())
            }
            Err(error) => (bad_request(error), Duration::ZERO),
        };
        if self.sender.send(received).await.is_err() {
            // Nobody takes the notifications any more, and the listener is about to stop.
            return empty_response(StatusCode::SERVICE_UNAVAILABLE);
        }
        if !delay.is_zero() {
            time::sleep(delay).await;
        }
        response
    }
}

/// The answer to a request that is not a `POST`: 405, naming `POST` as the one method allowed.
fn not_allowed() -> Response<Bytes> {
    let mut response = empty_response(StatusCode::METHOD_NOT_ALLOWED);
    response.headers_mut().typed_insert(iter::once(Method::POST).collect::<Allow>());
    response
}

/// The answer to a request that could not be read as a notification: a `BadRequestData` problem, which Table 6.3.2-1
/// maps to 400, whose detail is `error` and its causes.
fn bad_request(error: &ReceiveError) -> Response<Bytes> {
    let detail = iter::successors(Some::<&dyn Error>(error), |&error| error.source())
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(": ");
    let problem = ProblemDetails::builder()
        .error_type(ErrorType::BadRequestData)
        .title("Bad request data")
        .detail(detail)
        .build();
    problem_response(StatusCode::BAD_REQUEST, &problem)
}
