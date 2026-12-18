//! Why a remote context cannot be served at a path, or the path named.

use http::HeaderName;
use iri_rs::InvalidIri;
use url::{ParseError, Url};

/// Why [`RemoteContexts`](crate::scripted::RemoteContexts) cannot serve a document at a path, count its downloads or
/// name it as a reference.
///
/// The enum is `#[non_exhaustive]`: remote contexts that grow new settings bring new ways to fail.
// `InvalidIri` carries no `Clone` or equality, so neither can the error that chains it.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RemoteContextError {
    /// The path cannot be resolved against the base URL.
    #[error("the path cannot be resolved against the base URL")]
    Path(#[source] ParseError),
    /// The path resolves to a URL that is not below the base URL, or that carries a query or a fragment, which no
    /// path of a document has.
    #[error("{url} is not a path below the base URL")]
    Outside {
        /// The URL the path resolves to.
        url: Url,
    },
    /// A header of the answer has a value no header field carries: a media type no `Content-Type` can carry.
    #[error("the answer cannot carry its {name} header")]
    Header {
        /// The header.
        name: HeaderName,
    },
    /// The URL the path resolves to is not an IRI, so no `@context` can reference it: a URL whose path holds a
    /// character an IRI does not allow unencoded, such as `|`.
    #[error("{url} is not an IRI")]
    Iri {
        /// The URL.
        url: Url,
        /// Why.
        #[source]
        source: InvalidIri<String>,
    },
}
