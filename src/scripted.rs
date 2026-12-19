//! A scripted endpoint: canned answers to the requests of the API.
//!
//! A [`Script`] is a list of [`Expectation`]s, each an operation of [`http::operation`](crate::http::operation) and the
//! answers it is given. The script renders every expectation through the request pipeline, against the
//! [`ApiEndpoint`](crate::http::ApiEndpoint) it answers as, and answers each request it receives with the first expectation
//! whose request it matches. It serves two uses with the same matching:
//!
//! - a scripted broker, for testing the code of a client without a socket: it is a
//!   [`Transport`](crate::client::Transport), so a [`Client`](crate::client::Client) sends through it;
//! - a static context source, which a broker forwards requests to as to any context source: a forwarded request is an
//!   ordinary request of the API (NGSI-LD clause 4.3.6), so [`Script::respond`] answers it as any other.
//!
//! An answer is the outcome of the operation, written as the inverse of how the operation reads it: what the operation
//! reads back from the answer equals the outcome scripted, but for what a read takes from elsewhere than the answer,
//! for the `Link` lines a page could not read, and for the `@context` an answer gives a document. A
//! [`Page`](crate::http::Page) takes from the request it answers the tenant, the snapshot and the entity map the
//! request named, and the `Link` lines it could not read are not written, so they do not read back; a
//! [`ResponseHead`](crate::http::ResponseHead) holds the extensions a transport attached to the response it received,
//! which no answer carries.
//!
//! A document scripted without an `@context` reads back with the `@context` of the request it answers (clause 6.3.5)
//! whenever the answer carries that `@context` in its body (clause 6.3.6). A document of a JSON body, alone or in an
//! array, does when the request asks for `application/ld+json`, when no `Link` can name the `@context` of the request,
//! such as an inline context, and when another document of the array carries an `@context` of its own, so a page
//! mixing entities with and without one reads back with the `@context` of the request added to the others; a value
//! only attribute fragment and the metadata of stored `@context`s never do, and carry the `@context` in a `Link`
//! naming it alone whatever the request asks for, or not at all when no `Link` can name it. A `GeoJSON` Feature or
//! `FeatureCollection` does unless the request prefers `body=json` and a `Link` can name the `@context`, so a Feature,
//! or the page of a `FeatureCollection`, reads back with the `@context` of the request as its own. A page whose
//! Features carry an `@context` of their own is refused, as the Features of a `FeatureCollection` carry none (clause
//! 4.5.16.3). [`Script::respond`] says how each answer carries the `@context`.
//!
//! A problem is answered with its own `status` member, or else with the status Table 6.3.2-1 gives its type (clause
//! 6.3.3), and an [`UncheckedAnswer`] is an answer outside the specification.
//! [`Script::verify`] reports the expectations that were not called as often as they asked, and every
//! request no expectation matched unless the script tolerates them ([`Unmatched`]); [`Script::received`] lists every
//! request the script answered, as it received it.
//!
//! [`RemoteContexts`] serve the context documents an `@context` references, each at a path below a base URL, for a
//! broker or a client to download as remote contexts (NGSI-LD clause 5.5.6). A [`ContextAnswer`] is a context
//! document, with the header fields a server sends beside it such as caching directives, or an answer outside the
//! specification, such as an HTML page or a redirection. Serving again at a path replaces what it serves, and
//! [`RemoteContexts::downloads`] counts its downloads. Remote contexts are a [`Transport`](crate::client::Transport)
//! too, so a client loads remote contexts from them without a socket.
//!
//! With the `scripted-server` feature, a `Server` runs scripts and remote contexts on a socket, each under a path of
//! its own: a scripted broker that a client reaches over HTTP, static context sources that a broker forwards requests
//! to, and the context documents either downloads.
//!
//! ```
//! use http::StatusCode;
//! use iri_rs::{IriRefBuf, iri};
//! use ngsi_ld::{
//!     http::{
//!         ApiEndpoint,
//!         CreateOutcome,
//!         ResponseContext,
//!         headers::OptionalHeader,
//!         operation::{CreateEntity, Operation},
//!     },
//!     model::Entity,
//!     scripted::{Answer, Expectation, Script},
//! };
//! use url::Url;
//!
//! let endpoint = ApiEndpoint::builder()
//!     .base_url(Url::parse("http://broker.test/ngsi-ld/v1/")?)
//!     .build()?;
//! let vehicle = Entity::builder()
//!     .id(iri!("urn:ngsi-ld:Vehicle:A4567"))
//!     .entity_type("Vehicle")
//!     .property("speed", 80)
//!     .build()?;
//! let create = CreateEntity::builder().entity(&vehicle).build();
//! let created = CreateOutcome::Created {
//!     location: OptionalHeader::Valid(IriRefBuf::new(
//!         "/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567".to_owned(),
//!     )?),
//! };
//! let script = Script::builder()
//!     .endpoint(endpoint)
//!     .expectation(Expectation::of(&create).answer(Answer::outcome(created.clone())))
//!     .build()?;
//!
//! let request = create.to_request(script.endpoint())?;
//! let response = script.respond(&request);
//! assert_eq!(response.status(), StatusCode::CREATED);
//! assert_eq!(
//!     create.decode(&ResponseContext::new(&request), response)?,
//!     created
//! );
//! script.verify()?;
//! # Ok::<(), anyhow::Error>(())
//! ```
//!
//! # Scripts
//!
//! [`Script`], [`Expectation`], [`Calls`], [`Strictness`], [`Unmatched`], [`Answerable`].
//!
//! # Answers
//!
//! [`Answer`], [`UncheckedAnswer`].
//!
//! # Remote contexts
//!
//! [`RemoteContexts`], [`ContextAnswer`].
//!
//! # Errors
//!
//! [`ScriptError`], [`Unmet`], [`UnmetExpectation`], [`UnmatchedRequest`], [`RemoteContextError`].
#![cfg_attr(feature = "scripted-server", doc = "# Server")]
#![cfg_attr(feature = "scripted-server", doc = "")]
#![cfg_attr(feature = "scripted-server", doc = "[`Server`], [`Served`], [`ServerError`].")]
#![cfg_attr(feature = "scripted-server", doc = "")]
//! # Builders
//!
//! The builders of these types are in [`builders`].

#[cfg(feature = "scripted-server")]
pub use crate::scripted::server::{Server, error::ServerError, served::Served};
pub use crate::scripted::{
    answer::{Answer, unchecked::UncheckedAnswer},
    answerable::Answerable,
    calls::Calls,
    expectation::Expectation,
    remote_contexts::{RemoteContexts, context_answer::ContextAnswer, error::RemoteContextError},
    script::{Script, error::ScriptError},
    strictness::Strictness,
    unmatched::Unmatched,
    unmet::{UnmatchedRequest, Unmet, UnmetExpectation},
};

mod answer;
mod answerable;
pub mod builders;
mod calls;
mod canonical;
mod expectation;
mod in_turn;
mod journal;
mod remote_contexts;
mod requested_context;
mod script;
#[cfg(feature = "scripted-server")]
mod server;
mod strictness;
mod transport;
mod unmatched;
mod unmet;
