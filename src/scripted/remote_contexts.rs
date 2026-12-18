//! Remote contexts: the context documents a broker or a client downloads, each served at a path below a base URL.

use crate::{
    scripted::{
        ContextAnswer,
        RemoteContextError,
        answer::encoded::EncodedAnswer,
        canonical::path::Root,
        in_turn::InTurn,
        journal::{Journal, Matching},
        remote_contexts::document::{Document, Location},
    },
    shareable::shareable,
};
use bytes::Bytes;
use http::{HeaderValue, Method, Request, Response, StatusCode, header::ALLOW};
use iri_rs::IriRefBuf;
use std::{
    sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard},
    time::Duration,
};
use url::{Position, Url};

pub(super) mod context_answer;
mod document;
pub(super) mod error;

/// The context documents a server serves at URLs below a base URL, for a broker or a client to download as the remote
/// contexts an `@context` references (NGSI-LD clause 5.5.6).
///
/// [`RemoteContexts::new`] takes the base URL, which ends in `/`. Each document is served at a path, a relative
/// reference resolved against the base URL (RFC 3986 section 5): [`serve`](Self::serve) answers every download of the
/// path with one [`ContextAnswer`], [`serve_in_turn`](Self::serve_in_turn) answers them with answers in turn, the last
/// one repeating, as a document that changes once it was read, and [`serve_below`](Self::serve_below) answers every
/// path below a prefix, and the prefix itself. Each returns the URL it serves at, and
/// [`reference`](Self::reference) names a path as the IRI an `@context` references it by. Serving again at the same
/// path, or below the same prefix, replaces what was served there, with its answers in turn started again.
///
/// [`RemoteContexts::respond`] answers a request with the document served last at its path or below a prefix of it,
/// and [`downloads`](Self::downloads) counts the downloads of a path. Remote contexts are shared between threads, and
/// a test serves, replaces and counts documents while they are served. With the `scripted-server` feature, a `Server`
/// serves them on a socket.
///
/// ```
/// use bytes::Bytes;
/// use http::{HeaderValue, Request, StatusCode, header};
/// use ngsi_ld::{
///     model::{Context, LocalContext},
///     scripted::{ContextAnswer, RemoteContexts},
/// };
/// use std::str;
/// use url::Url;
///
/// let contexts = RemoteContexts::new(Url::parse("http://contexts.test/")?);
/// let vehicle = LocalContext::parse(r#"{"@context": {"speed": "https://example.org/speed"}}"#)?;
/// let url = contexts.serve(
///     "fleet/vehicle.jsonld",
///     ContextAnswer::document(&vehicle).header(
///         header::CACHE_CONTROL,
///         HeaderValue::from_static("max-age=3600"),
///     ),
/// )?;
/// assert_eq!(url.as_str(), "http://contexts.test/fleet/vehicle.jsonld");
/// let context = Context::from(contexts.reference("fleet/vehicle.jsonld")?);
/// assert_eq!(
///     context.link_target().map(|target| target.as_str()),
///     Some(url.as_str())
/// );
///
/// let response = contexts.respond(&Request::get(url.as_str()).body(Bytes::new())?);
/// assert_eq!(response.status(), StatusCode::OK);
/// assert_eq!(
///     response.headers()[header::CONTENT_TYPE],
///     "application/ld+json"
/// );
/// assert_eq!(
///     LocalContext::parse(str::from_utf8(response.body())?)?,
///     vehicle
/// );
/// assert_eq!(contexts.downloads("fleet/vehicle.jsonld")?, 1);
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug)]
pub struct RemoteContexts {
    /// The base URL the paths of the documents resolve against.
    base: Url,
    /// The root of the base URL, below which paths are compared.
    root: Root,
    /// The documents, in the order they were served.
    documents: RwLock<Vec<Document>>,
    /// The requests answered, in the order received.
    journal: Journal,
}

impl RemoteContexts {
    /// Remote contexts serving nothing yet below `base`.
    ///
    /// A path resolves against `base` as a relative reference does (RFC 3986 section 5), which replaces the last
    /// segment of its path, so `base` ends in `/`: below `http://contexts.test/fleet`, `vehicle.jsonld` resolves to
    /// `http://contexts.test/vehicle.jsonld`, which is not below it and is refused.
    #[must_use]
    pub fn new(base: Url) -> RemoteContexts {
        RemoteContexts {
            root: Root::of(&base),
            base,
            documents: RwLock::default(),
            journal: Journal::default(),
        }
    }

    /// The base URL the paths of the documents resolve against.
    #[must_use]
    pub const fn base(&self) -> &Url {
        &self.base
    }

    /// The root of the base URL, below which the remote contexts compare paths.
    #[cfg(feature = "scripted-server")]
    pub(in crate::scripted) const fn root(&self) -> &Root {
        &self.root
    }

    /// Answers every download of `path` with `answer`, in place of what was served at it, and returns the URL it is
    /// served at.
    ///
    /// # Errors
    ///
    /// Returns [`RemoteContextError::Path`] when `path` cannot be resolved against the base URL,
    /// [`RemoteContextError::Outside`] when it resolves to no path below it, and [`RemoteContextError::Header`] when
    /// the media type of `answer` is no field value.
    pub fn serve(&self, path: &str, answer: ContextAnswer) -> Result<Url, RemoteContextError> {
        self.serve_in_turn(path, answer, [])
    }

    /// Answers the downloads of `path` with `first`, then `then` in turn, the last answer repeating, in place of what
    /// was served at it, and returns the URL it is served at.
    ///
    /// # Errors
    ///
    /// Returns [`RemoteContextError::Path`] when `path` cannot be resolved against the base URL,
    /// [`RemoteContextError::Outside`] when it resolves to no path below it, and [`RemoteContextError::Header`] when
    /// the media type of an answer is no field value.
    pub fn serve_in_turn(&self, path: &str, first: ContextAnswer, then: impl IntoIterator<Item = ContextAnswer>) -> Result<Url, RemoteContextError> {
        let (url, segments) = self.resolve(path)?;
        self.place(Location::At(segments), first, then)?;
        Ok(url)
    }

    /// Answers every download of a path below `prefix`, and of `prefix` itself, with `answer`, in place of what was
    /// served below it, and returns the URL of the prefix. A path below the prefix is one whose segments start with
    /// those of the prefix, so `many/` covers `many/1` and `many`, but not `many-1`.
    ///
    /// # Errors
    ///
    /// Returns [`RemoteContextError::Path`] when `prefix` cannot be resolved against the base URL,
    /// [`RemoteContextError::Outside`] when it resolves to no path below it, and [`RemoteContextError::Header`] when
    /// the media type of `answer` is no field value.
    pub fn serve_below(&self, prefix: &str, answer: ContextAnswer) -> Result<Url, RemoteContextError> {
        let (url, segments) = self.resolve(prefix)?;
        self.place(Location::Below(Root::from_segments(segments)), answer, [])?;
        Ok(url)
    }

    /// The IRI an `@context` references the document at `path` by, whether a document is served there or not.
    ///
    /// # Errors
    ///
    /// Returns [`RemoteContextError::Path`] when `path` cannot be resolved against the base URL,
    /// [`RemoteContextError::Outside`] when it resolves to no path below it, and [`RemoteContextError::Iri`] when the
    /// URL it resolves to is not an IRI.
    pub fn reference(&self, path: &str) -> Result<IriRefBuf, RemoteContextError> {
        let (url, _) = self.resolve(path)?;
        IriRefBuf::new(url.as_str().to_owned()).map_err(|source| RemoteContextError::Iri { url, source })
    }

    /// How many `GET` requests of `path` the remote contexts answered, whatever they answered: the downloads of the
    /// documents served there, before and after any was replaced, and of none.
    ///
    /// # Errors
    ///
    /// Returns [`RemoteContextError::Path`] when `path` cannot be resolved against the base URL, and
    /// [`RemoteContextError::Outside`] when it resolves to no path below it.
    pub fn downloads(&self, path: &str) -> Result<usize, RemoteContextError> {
        let (_, segments) = self.resolve(path)?;
        Ok(self
            .journal
            .count(|request| request.method() == Method::GET && self.root.below(request.uri().path()).is_some_and(|below| below == segments)))
    }

    /// Every request the remote contexts answered, in the order received, each as it was received: its method, URI,
    /// version, headers and body.
    ///
    /// The remote contexts keep every request they answer for as long as they live. A request is listed before its
    /// answer is returned, so a client that has read an answer finds its request listed.
    #[must_use]
    pub fn received(&self) -> Vec<Request<Bytes>> {
        self.journal.requests()
    }

    /// Answers `request`.
    ///
    /// A `GET` or `HEAD` request is answered with the next answer of the document served last at its path or below a
    /// prefix of it, as the path of the request names it below the base URL, whatever host and port it names, and
    /// with its segments percent-decoded; its query is not compared. A request of a path where no document is served,
    /// or of no path below the base URL, is answered with 404 Not Found, and a request of any other method with 405
    /// Method Not Allowed and the methods allowed (RFC 9110 sections 15.5.5, 15.5.6 and 10.2.1). The answer to a
    /// `HEAD` request has no body (RFC 9110 section 9.3.2). The request is kept for [`received`](Self::received)
    /// before it is answered.
    ///
    /// The answer is given at once, whatever [delay](ContextAnswer::delayed) it was scripted with; a `Server` waits
    /// for the delay.
    #[must_use]
    pub fn respond(&self, request: &Request<Bytes>) -> Response<Bytes> {
        let (response, _delay) = self.answer(request);
        response
    }

    /// The answer to `request`, as [`respond`](Self::respond) gives it, and the delay a server waits for before it
    /// gives it.
    pub(in crate::scripted) fn answer(&self, request: &Request<Bytes>) -> (Response<Bytes>, Duration) {
        if request.method() != Method::GET && request.method() != Method::HEAD {
            self.journal.record(request, Matching::Unmatched);
            let allowed = EncodedAnswer::empty(StatusCode::METHOD_NOT_ALLOWED).with_lines(&ALLOW, [&HeaderValue::from_static("GET, HEAD")]);
            return (allowed.respond_to(request), Duration::ZERO);
        }
        let served = self.root.below(request.uri().path()).and_then(|segments| {
            self.read()
                .iter()
                .rev()
                .find_map(|document| document.take(&segments))
                .map(|answer| (answer.respond_to(request), answer.delay()))
        });
        let Some(answered) = served else {
            self.journal.record(request, Matching::Unmatched);
            return (EncodedAnswer::empty(StatusCode::NOT_FOUND).respond_to(request), Duration::ZERO);
        };
        self.journal.record(request, Matching::Matched);
        answered
    }

    /// The URL `path` resolves to against the base URL, and the percent-decoded segments of its path below it.
    ///
    /// # Errors
    ///
    /// Returns [`RemoteContextError::Path`] when `path` cannot be resolved, and [`RemoteContextError::Outside`] when
    /// the URL it resolves to is not below the base URL, as one of another origin or of a path outside it is, or
    /// carries a query or a fragment.
    fn resolve(&self, path: &str) -> Result<(Url, Vec<Vec<u8>>), RemoteContextError> {
        let url = self.base.join(path).map_err(RemoteContextError::Path)?;
        let same_origin = url[..Position::BeforePath] == self.base[..Position::BeforePath];
        let segments = (same_origin && url.query().is_none() && url.fragment().is_none())
            .then(|| self.root.below(url.path()))
            .flatten();
        let Some(segments) = segments else {
            return Err(RemoteContextError::Outside { url });
        };
        Ok((url, segments))
    }

    /// Serves at `location` the answers `first`, then `then` in turn, in place of the document served there.
    ///
    /// # Errors
    ///
    /// Returns [`RemoteContextError::Header`] when the media type of an answer is no field value.
    fn place(&self, location: Location, first: ContextAnswer, then: impl IntoIterator<Item = ContextAnswer>) -> Result<(), RemoteContextError> {
        let first = first.encode()?;
        let then = then.into_iter().map(ContextAnswer::encode).collect::<Result<Vec<_>, _>>()?;
        let mut documents = self.write();
        documents.retain(|document| !document.is_at(&location));
        documents.push(Document::new(location, InTurn::new(first, then)));
        Ok(())
    }

    /// The documents, to read, whatever thread panicked while it held them.
    fn read(&self) -> RwLockReadGuard<'_, Vec<Document>> {
        self.documents.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// The documents, to change, whatever thread panicked while it held them.
    fn write(&self) -> RwLockWriteGuard<'_, Vec<Document>> {
        self.documents.write().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Remote contexts are shared between the threads that serve them and the test that changes them.
const _: () = shareable::<RemoteContexts>();

#[cfg(test)]
mod tests;
