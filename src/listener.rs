//! A listening socket: it accepts connections, serves HTTP/1.1 and HTTP/2 on each, collects every request body whole
//! and hands the request to the [`Responder`] that answers it.
//!
//! The server of `scripted`, which serves scripts and remote contexts, and the notification receiver of `receiver`
//! each bring their own responder.

use crate::listener::{
    accept::{AcceptFailure, FailureStreak, Retry},
    stop::Stop,
};
use bytes::Bytes;
use http::{Request, Response, StatusCode};
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::{body::Incoming, rt::Executor, service::service_fn};
use hyper_util::{rt::TokioIo, server::conn::auto::Builder};
use std::{
    convert::Infallible,
    future,
    io,
    net::{SocketAddr, TcpListener},
    pin::pin,
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
    task::{Context, Poll},
};
use tokio::{
    net::{TcpListener as TokioListener, TcpStream},
    task::{JoinSet, yield_now},
};
use url::{ParseError, Url};

mod accept;
mod stop;

/// The largest request body a socket collects, 16 MiB; a larger body is answered with 413 Payload Too Large.
const MAX_BODY: usize = 16 * 1024 * 1024;

/// What answers the requests a socket receives.
pub(crate) trait Responder: Send + Sync + 'static {
    /// Answers `request`, whose body was collected whole.
    fn answer(&self, request: Request<Bytes>) -> impl Future<Output = Response<Bytes>> + Send;
}

/// A socket bound to its address, not yet serving.
///
/// The socket is registered with the Tokio runtime only once it is served, so a socket is bound or taken over outside
/// a runtime.
#[derive(Debug)]
pub(crate) struct Socket {
    /// The listening socket, in non-blocking mode.
    listener: TcpListener,
    /// The address it is bound to, with the port the system chose when port 0 was asked for.
    local_addr: SocketAddr,
}

impl Socket {
    /// Binds a socket to `address`.
    ///
    /// # Errors
    ///
    /// Returns the [`io::Error`] of a socket that cannot be bound, set to non-blocking mode, or whose address cannot be
    /// read back.
    pub(crate) fn bind(address: SocketAddr) -> io::Result<Socket> {
        Socket::adopt(TcpListener::bind(address)?)
    }

    /// Takes over `listener`, a socket already bound and listening, and sets it to non-blocking mode, which the
    /// runtime serving it requires.
    ///
    /// # Errors
    ///
    /// Returns the [`io::Error`] of a socket that cannot be set to non-blocking mode, or whose address cannot be read.
    pub(crate) fn adopt(listener: TcpListener) -> io::Result<Socket> {
        listener.set_nonblocking(true)?;
        let local_addr = listener.local_addr()?;
        Ok(Socket { listener, local_addr })
    }

    /// The address the socket is bound to.
    pub(crate) const fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// The `http` URL of `path` on the socket's address; `path` starts with `/`.
    ///
    /// # Errors
    ///
    /// Returns [`ParseError`] for an address no URL can name: an IPv6 address with a zone index.
    pub(crate) fn url(&self, path: &str) -> Result<Url, ParseError> {
        Url::parse(&format!("http://{}{path}", self.local_addr))
    }

    /// Serves every connection the socket accepts with `responder`, until `stop` completes.
    ///
    /// The socket is registered with the Tokio runtime polling the future, which must have IO enabled: polled outside
    /// such a runtime, the future panics.
    ///
    /// Each connection is a task of a set this future owns, and the streams of an HTTP/2 connection are tasks of a set
    /// the connection owns. Once the future is dropped, whether `stop` completed or it was aborted, the socket is
    /// closed, every connection and every stream is aborted, and a task the runtime polls before its abort takes effect
    /// is dropped unpolled: no code of `responder` runs on a later poll. A task another worker thread is polling at
    /// that moment finishes that poll, so a request already being handled there may still be answered.
    ///
    /// A connection that fails concerns that connection alone. An accept that fails is handled as [`AcceptFailure`]
    /// says: a [`Connection`](AcceptFailure::Connection) failure is skipped, an
    /// [`Unusable`](AcceptFailure::Unusable) one ends serving, and after a [`Shortage`](AcceptFailure::Shortage) the
    /// socket accepts again once one of its connections has ended, ends serving when none is open, and stops when
    /// `stop` completes first. Past a bound on the accepts in a row that fail as connection failures, the socket
    /// yields to the runtime before each further accept, until an accept succeeds, as [`FailureStreak`] counts them.
    ///
    /// # Errors
    ///
    /// Returns the [`io::Error`] of a socket the runtime cannot register, of an accept that fails as
    /// [`Unusable`](AcceptFailure::Unusable), and of one that fails as a [`Shortage`](AcceptFailure::Shortage) while no
    /// connection of the socket is open.
    pub(crate) async fn serve<R: Responder>(self, responder: Arc<R>, stop: impl Future<Output = ()> + Send) -> io::Result<()> {
        let listener = TokioListener::from_std(self.listener)?;
        let mut connections = JoinSet::new();
        let mut failures = FailureStreak::default();
        let stopped = Stop::default();
        let _stop_on_drop = stopped.set_on_drop();
        let mut stop = pin!(stop);
        loop {
            let accepted = future::poll_fn(|context| {
                // A connection is reaped as soon as it ends; how it ended concerns that connection alone.
                while let Poll::Ready(Some(_)) = connections.poll_join_next(context) {}
                if stop.as_mut().poll(context).is_ready() {
                    return Poll::Ready(None);
                }
                listener.poll_accept(context).map(Some)
            })
            .await;
            match accepted {
                None => return Ok(()),
                Some(Ok((stream, _))) => {
                    failures.accepted();
                    connections.spawn(stopped.guard(connection(stream, Arc::clone(&responder), stopped.clone())));
                }
                Some(Err(error)) => match AcceptFailure::of(&error) {
                    AcceptFailure::Unusable => return Err(error),
                    AcceptFailure::Connection => match failures.connection_failed() {
                        Retry::AtOnce => {}
                        Retry::AfterYield => yield_now().await,
                    },
                    AcceptFailure::Shortage if connections.is_empty() => return Err(error),
                    AcceptFailure::Shortage => {
                        let stopping = future::poll_fn(|context| {
                            if stop.as_mut().poll(context).is_ready() {
                                return Poll::Ready(true);
                            }
                            connections.poll_join_next(context).map(|_| false)
                        })
                        .await;
                        if stopping {
                            return Ok(());
                        }
                    }
                },
            }
        }
    }
}

/// Serves the requests of the connection `stream`, over HTTP/1.1 or HTTP/2 as the client speaks, until it closes and
/// every stream it started has ended.
///
/// The connection and its HTTP/2 streams are tasks of a set this future owns, so dropping it aborts them all, and each
/// task is guarded by `stop`, the flag of the socket that accepted the connection.
async fn connection<R: Responder>(stream: TcpStream, responder: Arc<R>, stop: Stop) {
    let tasks = Arc::new(Tasks { set: Mutex::default(), stop });
    let executor = StreamExecutor { tasks: Arc::downgrade(&tasks) };
    let service = service_fn(move |request| {
        let responder = Arc::clone(&responder);
        async move { Ok::<_, Infallible>(answer(&*responder, request).await) }
    });
    tasks.spawn(async move {
        // How a connection ends (closed, broken off by the client, or failing on bytes that are not HTTP) concerns that
        // connection alone, so the outcome is dropped and the socket goes on serving the others.
        let _ = Builder::new(executor).serve_connection(TokioIo::new(stream), service).await;
    });
    future::poll_fn(|context| tasks.poll_ended(context)).await;
}

/// The tasks of one connection: the task serving it and, over HTTP/2, a task for each of its streams.
#[derive(Debug)]
struct Tasks {
    /// The tasks.
    set: Mutex<JoinSet<()>>,
    /// The flag of the socket that accepted the connection, which guards every task.
    stop: Stop,
}

impl Tasks {
    /// Spawns `task` as one of the tasks, guarded by the flag of the socket.
    fn spawn(&self, task: impl Future<Output = ()> + Send + 'static) {
        self.lock().spawn(self.stop.guard(task));
    }

    /// Reaps the tasks that ended, and completes once none is left.
    fn poll_ended(&self, context: &mut Context<'_>) -> Poll<()> {
        let mut tasks = self.lock();
        loop {
            match tasks.poll_join_next(context) {
                // How a task ended concerns that task alone.
                Poll::Ready(Some(_)) => {}
                Poll::Ready(None) => return Poll::Ready(()),
                Poll::Pending => return Poll::Pending,
            }
        }
    }

    /// The set of tasks, whatever task panicked while it held it.
    fn lock(&self) -> MutexGuard<'_, JoinSet<()>> {
        self.set.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The executor an HTTP/2 connection spawns its streams with, each as one of the [`Tasks`] of the connection.
///
/// Each stream keeps a copy of the executor, so it holds the tasks weakly: the tasks end with the connection that owns
/// them.
#[derive(Debug, Clone)]
struct StreamExecutor {
    /// The tasks of the connection.
    tasks: Weak<Tasks>,
}

impl<F: Future<Output = ()> + Send + 'static> Executor<F> for StreamExecutor {
    fn execute(&self, stream: F) {
        // A stream started once the connection is gone answers nobody, so it is dropped.
        if let Some(tasks) = self.tasks.upgrade() {
            tasks.spawn(stream);
        }
    }
}

/// Collects the body of `request` and answers it with `responder`, in the HTTP version of `request`, whatever version
/// `responder` answered with.
///
/// A body over [`MAX_BODY`] is answered with 413 Payload Too Large, and a body that breaks off or whose framing is
/// not HTTP with 400 Bad Request; `responder` sees neither.
async fn answer<R: Responder>(responder: &R, request: Request<Incoming>) -> Response<Full<Bytes>> {
    let (head, body) = request.into_parts();
    let version = head.version;
    let response = match Limited::new(body, MAX_BODY).collect().await {
        Ok(collected) => responder.answer(Request::from_parts(head, collected.to_bytes())).await,
        Err(error) if error.is::<LengthLimitError>() => empty_response(StatusCode::PAYLOAD_TOO_LARGE),
        Err(_) => empty_response(StatusCode::BAD_REQUEST),
    };
    let mut response = response.map(Full::new);
    *response.version_mut() = version;
    response
}

/// A response with `code` and no body.
pub(crate) fn empty_response(code: StatusCode) -> Response<Bytes> {
    let mut response = Response::new(Bytes::new());
    *response.status_mut() = code;
    response
}
