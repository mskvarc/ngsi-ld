//! What a server serves, each below a root of its own.

use crate::scripted::{RemoteContexts, Script, canonical::path::Root};
use bytes::Bytes;
use http::{Request, Response};
use std::{sync::Arc, time::Duration};
use url::Url;

/// What a [`Server`](crate::scripted::Server) serves below a root of its own: a script, below the base URL of its
/// endpoint, or remote contexts, below their base URL.
///
/// [`Server::serve`](crate::scripted::Server::serve) takes either from its `Arc`, so a server serving scripts alone or
/// remote contexts alone is given them as they are, and one serving both is given each as a `Served`.
///
/// ```
/// use ngsi_ld::{
///     http::ApiEndpoint,
///     scripted::{RemoteContexts, Script, Served},
/// };
/// use std::sync::Arc;
/// use url::Url;
///
/// let source = Arc::new(
///     Script::builder()
///         .endpoint(
///             ApiEndpoint::builder()
///                 .base_url(Url::parse("http://source.test/ngsi-ld/v1/")?)
///                 .build()?,
///         )
///         .build()?,
/// );
/// let contexts = Arc::new(RemoteContexts::new(Url::parse(
///     "http://source.test/contexts/",
/// )?));
/// let served = [Served::from(source), Served::from(contexts)];
/// # let _ = served;
/// # Ok::<(), anyhow::Error>(())
/// ```
///
/// The enum is `#[non_exhaustive]`: a server may come to serve other kinds of canned answers.
#[derive(Debug, Clone, derive_more::From)]
#[non_exhaustive]
pub enum Served {
    /// A script, answering below the base URL of its endpoint.
    Script(Arc<Script>),
    /// Remote contexts, served below their base URL.
    RemoteContexts(Arc<RemoteContexts>),
}

impl Served {
    /// The root below which it answers.
    pub(super) fn root(&self) -> &Root {
        match self {
            Served::Script(script) => script.root(),
            Served::RemoteContexts(contexts) => contexts.root(),
        }
    }

    /// The base URL whose path is its root.
    pub(super) fn base_url(&self) -> &Url {
        match self {
            Served::Script(script) => script.endpoint().base_url(),
            Served::RemoteContexts(contexts) => contexts.base(),
        }
    }

    /// The answer to `request`, and the delay a server waits for before it gives it.
    pub(super) fn answer(&self, request: &Request<Bytes>) -> (Response<Bytes>, Duration) {
        match self {
            Served::Script(script) => script.answer(request),
            Served::RemoteContexts(contexts) => contexts.answer(request),
        }
    }
}
