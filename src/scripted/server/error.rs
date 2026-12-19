//! Why a server could not listen, name its endpoint, or go on serving.

use crate::http::ApiEndpointError;
use std::{io, net::SocketAddr};
use url::Url;

/// Why a [`Server`](crate::scripted::Server) could not be bound, could not name its URL or its endpoint, could not
/// serve its scripts and remote contexts, or stopped serving.
///
/// The enum is `#[non_exhaustive]`: a server that grows new settings brings new ways to fail.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ServerError {
    /// The socket could not be bound to the address, or its address could not be read back.
    #[error("the server cannot listen on {address}")]
    Bind {
        /// The address asked for.
        address: SocketAddr,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// The socket the server was given cannot be served: it cannot be set to non-blocking mode, or its address cannot
    /// be read.
    #[error("the socket the server was given cannot be served")]
    Socket(#[source] io::Error),
    /// The address the server is bound to names no URL, as an IPv6 address with a zone index does.
    #[error("the address {address} of the server names no URL")]
    Url {
        /// The address the server is bound to.
        address: SocketAddr,
        /// Why.
        #[source]
        source: url::ParseError,
    },
    /// The URL of the server cannot be the API root of an endpoint.
    #[error("the URL of the server cannot be an API root")]
    ApiEndpoint(#[source] ApiEndpointError),
    /// Two of the scripts and remote contexts served answer below the same root, so no request could tell them apart.
    #[error("another script or remote contexts already answer below the root of {base_url}")]
    SharedRoot {
        /// The base URL of one of them: the base URL of the endpoint of a script, or of remote contexts.
        base_url: Url,
    },
    /// The runtime could not register the socket, or an accept failed and the server stopped serving: the socket is not
    /// listening or is no open socket (`EINVAL`, `EBADF`, `ENOTSOCK`), the address argument of the accept is not
    /// writable (`EFAULT`), the error is of the kind `InvalidInput` or `Unsupported`, or the accept failed for another
    /// reason than the connection being accepted, such as a want of file descriptors (`EMFILE`, `ENFILE`), while no
    /// connection was open to free what it lacked.
    #[error("the server can no longer accept connections")]
    Accept(#[source] io::Error),
}
