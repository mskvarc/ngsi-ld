//! Scripts and remote contexts on a socket: a scripted broker, static context sources and the context documents they
//! reference, which a client or a broker reaches over HTTP.

use crate::{
    http::ApiEndpoint,
    listener::Socket,
    scripted::{Served, ServerError, server::routes::Routes},
};
use std::{
    future,
    net::{SocketAddr, TcpListener},
    sync::Arc,
};
use url::Url;

pub(super) mod error;
mod routes;
pub(super) mod served;

/// The path of the API root below the server's address, `/ngsi-ld/v1/`, which the resource paths of NGSI-LD clause 6.2
/// are relative to.
const API_ROOT: &str = "/ngsi-ld/v1/";

/// [`Script`](crate::scripted::Script)s and [`RemoteContexts`](crate::scripted::RemoteContexts) on a socket: a scripted
/// broker for a client under test, static context sources that a broker forwards requests to (NGSI-LD clause 4.3.6),
/// and the context documents a broker or a client downloads (clause 5.5.6).
///
/// [`Server::bind`] binds the socket, or `Server::try_from` takes over a [`TcpListener`] already bound and listening,
/// such as one a test answered itself until the server takes over, and keeps its port. [`Server::endpoint`] names the
/// API root under it, `http://{address}/ngsi-ld/v1/`, for a script to answer as, [`Server::url`] names its root,
/// `http://{address}/`, for remote contexts to serve below, and [`Server::serve`] answers every request with
/// [`Script::respond`](crate::scripted::Script::respond) or
/// [`RemoteContexts::respond`](crate::scripted::RemoteContexts::respond). Serving runs on a Tokio runtime with IO
/// enabled. The server speaks HTTP/1.1 and, to a client that starts with it, HTTP/2, and each response has the HTTP version of
/// the request it answers. It collects each request body whole, up to 16 MiB, and answers a larger body with 413
/// Payload Too Large. An answer scripted with a delay ([`Answer::delayed`](crate::scripted::Answer::delayed),
/// [`ContextAnswer::delayed`](crate::scripted::ContextAnswer::delayed)) is given once its delay has passed since the
/// request arrived.
///
/// A server serves one script or several, and remote contexts, each answering below a root that is a path of its own
/// on the server, as context sources registered under several paths of one address: a request goes to the one whose
/// root is the longest its path is below, and a request below no root is answered with 404 Not Found. A script or
/// remote contexts whose root is `/` answer every request nothing else does.
///
/// Serving is a future that runs until it is dropped: every connection is a task it owns, so dropping or aborting it
/// closes the socket and every connection, and no code of a script or of remote contexts runs on a later poll. A
/// request another worker thread is handling at that moment may still be answered, and take its call. A connection
/// that fails, such as one a client broke off, concerns that connection alone.
///
/// ```
/// # #[cfg(not(feature = "reqwest"))]
/// # fn main() {}
/// # #[cfg(feature = "reqwest")]
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() -> anyhow::Result<()> {
/// use iri_rs::iri;
/// use ngsi_ld::{
///     client::{Client, ReqwestTransport},
///     http::{BatchOutcome, operation::DeleteEntity},
///     model::EntityId,
///     scripted::{Answer, Expectation, Script, Server},
/// };
/// use std::{net::SocketAddr, sync::Arc};
///
/// let server = Server::bind(SocketAddr::from(([127, 0, 0, 1], 0)))?;
/// let endpoint = server.endpoint()?;
/// let id = EntityId::from(iri!("urn:ngsi-ld:Vehicle:A4567"));
/// let delete = DeleteEntity::builder().id(&id).build();
/// let script = Arc::new(
///     Script::builder()
///         .endpoint(endpoint.clone())
///         .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Done)))
///         .build()?,
/// );
/// let serving = tokio::spawn(server.serve([Arc::clone(&script)])?);
///
/// let client = Client::builder()
///     .base_url(endpoint.base_url().clone())
///     .transport(ReqwestTransport::try_default()?)
///     .build()?;
/// assert_eq!(
///     client.entities().delete(&id).send().await?,
///     BatchOutcome::Done
/// );
/// script.verify()?;
/// serving.abort();
/// # Ok(())
/// # }
/// ```
///
/// Remote contexts are served the same way, and a test changes what they serve while they are served:
///
/// ```
/// # #[cfg(not(feature = "reqwest"))]
/// # fn main() {}
/// # #[cfg(feature = "reqwest")]
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() -> anyhow::Result<()> {
/// use http::StatusCode;
/// use ngsi_ld::{
///     model::LocalContext,
///     scripted::{ContextAnswer, RemoteContexts, Server},
/// };
/// use std::{net::SocketAddr, sync::Arc};
///
/// let server = Server::bind(SocketAddr::from(([127, 0, 0, 1], 0)))?;
/// let contexts = Arc::new(RemoteContexts::new(server.url()?));
/// let serving = tokio::spawn(server.serve([Arc::clone(&contexts)])?);
///
/// let vehicle = LocalContext::parse(r#"{"@context": {"speed": "https://example.org/speed"}}"#)?;
/// let url = contexts.serve("vehicle.jsonld", ContextAnswer::document(&vehicle))?;
/// let downloaded = reqwest::get(url.clone()).await?;
/// assert_eq!(downloaded.status(), StatusCode::OK);
/// assert_eq!(LocalContext::parse(&downloaded.text().await?)?, vehicle);
///
/// let renamed =
///     LocalContext::parse(r#"{"@context": {"speed": "https://example.org/velocity"}}"#)?;
/// contexts.serve("vehicle.jsonld", ContextAnswer::document(&renamed))?;
/// assert_eq!(
///     LocalContext::parse(&reqwest::get(url).await?.text().await?)?,
///     renamed
/// );
/// assert_eq!(contexts.downloads("vehicle.jsonld")?, 2);
/// serving.abort();
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
pub struct Server {
    /// The bound socket.
    socket: Socket,
}

impl Server {
    /// Binds a server to `address`; port 0 asks the system for a free port, which
    /// [`local_addr`](Server::local_addr) reads back.
    ///
    /// # Errors
    ///
    /// Returns [`ServerError::Bind`] when the socket cannot be bound to `address`, or its address cannot be read back.
    pub fn bind(address: SocketAddr) -> Result<Server, ServerError> {
        Socket::bind(address)
            .map(|socket| Server { socket })
            .map_err(|source| ServerError::Bind { address, source })
    }

    /// The address the server is bound to.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.socket.local_addr()
    }

    /// The URL of the root of the server, `http://{address}/`: a base URL for remote contexts to serve their
    /// documents below.
    ///
    /// # Errors
    ///
    /// Returns [`ServerError::Url`] when the address names no URL, as an IPv6 address with a zone index does.
    pub fn url(&self) -> Result<Url, ServerError> {
        self.url_of("/")
    }

    /// The endpoint whose API root is `/ngsi-ld/v1/` under the server's address, on the default tenant: an endpoint
    /// for a script to answer as, and the one a client sends to or a registration names (clause 6.2).
    ///
    /// # Errors
    ///
    /// Returns [`ServerError::Url`] when the address names no URL, as an IPv6 address with a zone index does, and
    /// [`ServerError::ApiEndpoint`] when the URL cannot be an API root.
    pub fn endpoint(&self) -> Result<ApiEndpoint, ServerError> {
        ApiEndpoint::builder()
            .base_url(self.url_of(API_ROOT)?)
            .build()
            .map_err(ServerError::ApiEndpoint)
    }

    /// Serves every request with `served`, scripts and remote contexts, until the future is dropped: each request with
    /// the one whose root is the longest one its path is below, and a request below no root with 404 Not Found. The
    /// root of a script is the path of the base URL of its endpoint, and the root of remote contexts the path of their
    /// base URL; their hosts and ports are not compared.
    ///
    /// The future owns the socket and every connection: dropping it, or aborting the task that runs it, closes them
    /// all, and no code of a script or of remote contexts runs on a later poll. A request another worker thread is
    /// handling at that moment may still be answered, and take its call. A connection that fails, such as one the
    /// client broke off, concerns that connection alone.
    ///
    /// An accept that fails is read by its error number on Unix, where accept(2) gives the number a meaning of its
    /// own, and otherwise by its [`io::ErrorKind`](std::io::ErrorKind):
    ///
    /// - one that fails for the connection being accepted alone is skipped: `EPROTO`, `ENOPROTOOPT`, `EHOSTDOWN` or
    ///   `EOPNOTSUPP`, on Linux and Android also `ENONET`, `ENOSR`, `ESOCKTNOSUPPORT` or `EPROTONOSUPPORT`, or an error
    ///   of the kind `ConnectionAborted`, `ConnectionRefused`, `ConnectionReset`, `HostUnreachable`, `Interrupted`,
    ///   `NetworkDown`, `NetworkUnreachable`, `PermissionDenied` or `TimedOut`; once more than 64 accepts in a row
    ///   have failed so, the server yields to the runtime before each further accept, until an accept succeeds;
    /// - one on a socket that is not listening or is no open socket, or whose address argument is not writable, ends
    ///   serving: `EINVAL`, `EBADF`, `ENOTSOCK` or `EFAULT`, or an error of the kind `InvalidInput` or `Unsupported`;
    /// - any other, such as one for want of file descriptors (`EMFILE`, `ENFILE`), buffers or memory, is tried again
    ///   once one of the server's connections has ended, and ends serving when none is open.
    ///
    /// # Errors
    ///
    /// Returns [`ServerError::SharedRoot`] at once when two of `served` answer below the same root. The future
    /// completes with [`ServerError::Accept`] when the runtime cannot register the socket, with the error of an accept
    /// that ends serving, and with the error of an accept that is tried again once a connection has ended while no
    /// connection is open.
    ///
    /// # Panics
    ///
    /// The future panics when it is polled outside a Tokio runtime with IO enabled, and when it gives a delayed answer
    /// on a runtime whose timer is disabled.
    pub fn serve<S: Into<Served>>(self, served: impl IntoIterator<Item = S>) -> Result<impl Future<Output = Result<(), ServerError>> + Send, ServerError> {
        let routes = Arc::new(Routes::new(served.into_iter().map(Into::into))?);
        Ok(async move { self.socket.serve(routes, future::pending()).await.map_err(ServerError::Accept) })
    }

    /// The URL of `path`, which starts with `/`, under the server's address.
    ///
    /// # Errors
    ///
    /// Returns [`ServerError::Url`] when the address names no URL.
    fn url_of(&self, path: &str) -> Result<Url, ServerError> {
        self.socket.url(path).map_err(|source| ServerError::Url {
            address: self.local_addr(),
            source,
        })
    }
}

impl TryFrom<TcpListener> for Server {
    type Error = ServerError;

    /// Takes over `listener`, a socket already bound and listening, as a server on its address, and sets it to
    /// non-blocking mode. Connections the socket queued before are served once the server serves.
    ///
    /// # Errors
    ///
    /// Returns [`ServerError::Socket`] when the socket cannot be set to non-blocking mode, or its address cannot be
    /// read.
    fn try_from(listener: TcpListener) -> Result<Server, ServerError> {
        Socket::adopt(listener).map(|socket| Server { socket }).map_err(ServerError::Socket)
    }
}
