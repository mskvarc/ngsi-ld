//! A script: the expectations of an endpoint, the requests they answer, and the check that they were met.

use crate::{
    http::ApiEndpoint,
    scripted::{
        Answerable,
        Expectation,
        ScriptError,
        Unmatched,
        Unmet,
        answer::problem,
        canonical::{CanonicalRequest, path::Root},
        expectation::Compile,
        journal::{Journal, Matching},
        script::rule::Rule,
    },
    shareable::shareable,
};
use bon::bon;
use bytes::Bytes;
use http::{Request, Response};
use std::time::Duration;

pub(super) mod error;
pub(super) mod rule;

/// The canned answers of an endpoint: a scripted broker for testing a client, or a static context source that a broker
/// forwards requests to.
///
/// A script is built from the [`ApiEndpoint`] it answers as and its expectations, which [`Script::builder`] renders
/// through the request pipeline and whose answers it writes, refusing what cannot be answered. [`Script::respond`]
/// answers a request with the first expectation, in declaration order, whose request it matches and that has a call
/// left; a request no expectation matches is answered with an `OperationNotSupported` problem (NGSI-LD Table
/// 6.3.2-1). [`Script::verify`] reports the expectations not called as often as they ask and, unless the script
/// tolerates them as [`Unmatched`] says, every request no expectation matched; [`Script::received`] lists every request
/// the script answered, as it received it.
///
/// The path of a request is compared below the root of the endpoint, whatever host and port it names, and the tenant
/// of the endpoint is required of every request. [`Strictness`](crate::scripted::Strictness) says which parts of a
/// request must be equal, and each part compares as follows:
///
/// - the path and the names and values of the parameters are percent-decoded, and nothing else is (RFC 3986 section
///   2.1): a `+` is a literal `+`, not a space;
/// - a value of a query language (`q`, `csf`, `scopeQ`, `type`, `pick`, `omit`, `lang`, `orderBy`), a date-time and a
///   duration compare in the form their grammar prints them again, so `q=(speed>50)` matches `q=speed>50`, but the
///   order of alternatives counts: `type=Vehicle|Bus` does not match `type=Bus|Vehicle`; a value that does not parse
///   compares as its decoded text;
/// - the lists `id`, `attrs`, `options` and `aggrMethods` compare as sets of their items;
/// - every other parameter compares as its decoded text, a representation included: `format=simplified` matches
///   neither `format=keyValues` nor `options=keyValues`;
/// - the `@context` compares as the one the request names, read as [`Script::respond`] reads it, at every
///   [`Strictness`](crate::scripted::Strictness): the same terms in another `@context` mean something else (clause
///   6.3.5), and a request naming none is in the core context, so it matches a request whose `Link` names the core
///   context;
/// - the `Content-Type` compares by its media type, without its parameters;
/// - a body that is JSON compares as JSON, with the members of an object in any order and every number as written, so
///   `80` does not match `80.0`; any other body compares as bytes.
///
/// A script is shared between threads, so concurrent requests each take a call of their own, and it is a
/// [`Transport`](crate::client::Transport):
///
/// ```
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() -> anyhow::Result<()> {
/// use iri_rs::iri;
/// use ngsi_ld::{
///     client::Client,
///     http::{ApiEndpoint, BatchOutcome, operation::DeleteEntity},
///     model::EntityId,
///     scripted::{Answer, Expectation, Script},
/// };
/// use url::Url;
///
/// let root = Url::parse("http://broker.test/ngsi-ld/v1/")?;
/// let id = EntityId::from(iri!("urn:ngsi-ld:Vehicle:A4567"));
/// let delete = DeleteEntity::builder().id(&id).build();
/// let script = Script::builder()
///     .endpoint(ApiEndpoint::builder().base_url(root.clone()).build()?)
///     .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Done)))
///     .build()?;
///
/// let client = Client::builder()
///     .base_url(root)
///     .transport(&script)
///     .build()?;
/// assert_eq!(
///     client.entities().delete(&id).send().await?,
///     BatchOutcome::Done
/// );
/// script.verify()?;
/// assert_eq!(
///     script.received()[0].uri().path(),
///     "/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567"
/// );
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
pub struct Script {
    /// The endpoint the script answers as.
    endpoint: ApiEndpoint,
    /// The root of the endpoint, below which paths are compared.
    root: Root,
    /// The expectations, in declaration order.
    rules: Vec<Rule>,
    /// What the script does with a request no expectation matches.
    unmatched: Unmatched,
    /// The requests the script answered, in the order received.
    journal: Journal,
}

#[bon]
impl Script {
    /// Starts the builder of a script answering as `endpoint`; `expectation` adds an expectation, tried after those
    /// added before it, and `unmatched` says what the script does with a request no expectation matches,
    /// [`Unmatched::Reported`] by default.
    ///
    /// # Errors
    ///
    /// `build()` returns [`ScriptError`] for the first expectation whose operation refuses to build its request, whose
    /// outcome answers a status its operation does not define or does not read back as an outcome of its operation,
    /// whose page holds a `GeoJSON` Feature carrying its own `@context`, whose answer holds a header value no header
    /// field carries, or whose problem has no status.
    #[builder]
    pub fn new<'o>(
        #[builder(field)] expectations: Vec<Box<dyn Compile + 'o>>,
        endpoint: ApiEndpoint,
        #[builder(default)] unmatched: Unmatched,
    ) -> Result<Script, ScriptError> {
        let root = Root::of(endpoint.base_url());
        let rules = expectations
            .into_iter()
            .enumerate()
            .map(|(index, expectation)| expectation.compile(&endpoint, &root, index))
            .collect::<Result<_, _>>()?;
        Ok(Script {
            endpoint,
            root,
            rules,
            unmatched,
            journal: Journal::default(),
        })
    }
}

impl<'o, S: script_builder::State> ScriptBuilder<'o, S> {
    /// Adds `expectation`, tried after the expectations added before it.
    pub fn expectation<O: Answerable>(mut self, expectation: Expectation<'o, O>) -> Self {
        self.expectations.push(Box::new(expectation));
        self
    }
}

impl Script {
    /// The endpoint the script answers as, against which the requests of its expectations were built.
    #[must_use]
    pub const fn endpoint(&self) -> &ApiEndpoint {
        &self.endpoint
    }

    /// The root of the endpoint, below which the script compares paths.
    #[cfg(feature = "scripted-server")]
    pub(in crate::scripted) const fn root(&self) -> &Root {
        &self.root
    }

    /// Answers `request`.
    ///
    /// The answer is the one of the first expectation, in declaration order, that matches the request and has a call
    /// left, which it takes. A request no expectation matches is answered with an `OperationNotSupported` problem, and
    /// [`verify`](Self::verify) reports it unless the script tolerates it ([`Unmatched`]). The request is kept for
    /// [`received`](Self::received) before it is answered.
    /// The answer to a HEAD request has no body (RFC 9110 section 9.3.2). It is given at once, whatever
    /// [delay](crate::scripted::Answer::delayed) it was scripted with; a `Server` waits for the delay.
    ///
    /// An answer whose body holds NGSI-LD terms carries the `@context` of the request (clause 6.3.5): the `@context`
    /// member of its body when it is a POST, PATCH or PUT sent as `application/ld+json`, else the one the JSON-LD
    /// context link of its `Link` names, else the core context. A body, a member or a link-value that cannot be read
    /// counts as absent, so a request whose context link is malformed is answered as one without it.
    ///
    /// A body of documents without an `@context` of its own carries it in a `Link` that names it alone, beside an
    /// `application/json` body (clause 6.3.6); no other link-value of the request is sent back. When the `Accept` of
    /// the request weighs `application/ld+json` above `application/json` (clause 6.3.4), or whatever the `Accept` when
    /// no `Link` can name the `@context`, as an inline context or an array of contexts, the body is sent as
    /// `application/ld+json` with no context link instead, each document carrying the `@context` as its last member; a
    /// document read from it keeps that `@context`. An empty array of documents, a value only attribute fragment and
    /// the metadata of stored `@context`s keep the `Link` whatever the `Accept`, and carry no `@context` when no `Link`
    /// can name it.
    ///
    /// A `GeoJSON` Feature or `FeatureCollection` without an `@context` carries it as its last member, with no context
    /// link (clause 6.3.6). When the `Prefer` of the request states `body=json`, it carries it in a `Link` instead, and
    /// as its last member still when no `Link` can name it. A `Prefer` that cannot be read counts as absent.
    ///
    /// A body carrying an `@context` of its own carries no context link: a `GeoJSON` Feature carrying one beside its
    /// other members or in its `properties`, or a `FeatureCollection` carrying one, is sent as `application/geo+json`,
    /// and any other body as `application/ld+json`, each of its documents without an `@context` carrying the one of the
    /// request. Problems and the results of a 207 are sent as `application/json`; they, bodies without NGSI-LD terms and
    /// empty bodies carry no `@context`.
    #[must_use]
    pub fn respond(&self, request: &Request<Bytes>) -> Response<Bytes> {
        let (response, _delay) = self.answer(request);
        response
    }

    /// The answer to `request`, as [`respond`](Self::respond) gives it, and the delay a server waits for before it
    /// gives it.
    pub(in crate::scripted) fn answer(&self, request: &Request<Bytes>) -> (Response<Bytes>, Duration) {
        let received = CanonicalRequest::of(request, &self.root);
        if let Some(answer) = self.rules.iter().find_map(|rule| rule.take(&received)) {
            self.journal.record(request, Matching::Matched);
            return (answer.respond_to(request), answer.delay());
        }
        self.journal.record(request, Matching::Unmatched);
        (problem::not_supported(request).respond_to(request), Duration::ZERO)
    }

    /// Every request the script answered, matched or not, in the order received, each as it was received: its method,
    /// URI, version, headers and body.
    ///
    /// The script keeps every request it answers for as long as it lives. A request is listed before its answer is
    /// returned, so a client that has read an answer finds its request listed.
    #[must_use]
    pub fn received(&self) -> Vec<Request<Bytes>> {
        self.journal.requests()
    }

    /// Checks that every expectation was called as often as it asks and, unless the script tolerates them
    /// ([`Unmatched::Tolerated`]), that every request was matched.
    ///
    /// # Errors
    ///
    /// Returns [`Unmet`] listing the expectations that were not called as often as they ask and the requests no
    /// expectation matched, unless the script tolerates them.
    pub fn verify(&self) -> Result<(), Unmet> {
        let expectations: Vec<_> = self.rules.iter().filter_map(Rule::unmet).collect();
        let requests = match self.unmatched {
            Unmatched::Reported => self.journal.unmatched(),
            Unmatched::Tolerated => Vec::new(),
        };
        if expectations.is_empty() && requests.is_empty() {
            Ok(())
        } else {
            Err(Unmet::new(expectations, requests))
        }
    }
}

/// A script is shared between the threads that send requests through it, as a transport is.
const _: () = shareable::<Script>();
