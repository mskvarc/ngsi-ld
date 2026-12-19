//! The form a request is compared in.
//!
//! The request of an expectation and a received request are both put in this form, so two spellings of the same
//! request compare equal: the path is percent-decoded below the root of the endpoint, a value of a query language is
//! parsed and printed again, a list with no meaningful order is a set, the body is JSON when it parses as JSON, its
//! `geoQ` read and written again, and the `@context` is the one the request names (NGSI-LD clause 6.3.5), the core
//! context when it names none. The request of an expectation also knows the members of its body that the binding
//! implies, which a received body may leave out.

use crate::{
    model::Context,
    scripted::{
        Strictness,
        canonical::{body::Body, headers::RequestHeaders, parameters::Parameters, path::Root},
        requested_context::requested_context,
    },
};
use bytes::Bytes;
use http::{Method, Request};

mod body;
mod headers;
mod parameters;
pub(super) mod path;

/// A request in the form it is compared in.
#[derive(Debug)]
pub(super) struct CanonicalRequest {
    /// The method.
    method: Method,
    /// The percent-decoded segments of the path below the root of the endpoint; `None` when the path is not below it,
    /// which no request matches.
    path: Option<Vec<Vec<u8>>>,
    /// The parameters of the query string.
    parameters: Parameters,
    /// The headers compared: `NGSILD-Tenant`, `NGSILD-Snapshot`, `NGSILD-EntityMap` and the media type of
    /// `Content-Type`.
    headers: RequestHeaders,
    /// The `@context` the request names, in which its parameters and its body are written.
    context: Context,
    /// The body.
    body: Body,
    /// The members of the body the binding implies, which a received body may leave out; none for a received
    /// request.
    implied: &'static [&'static str],
}

impl CanonicalRequest {
    /// The form of `request`, whose path is read below `root`.
    pub(super) fn of(request: &Request<Bytes>, root: &Root) -> CanonicalRequest {
        CanonicalRequest {
            // The form outlives the request it is read from; a method is a small value.
            method: request.method().clone(),
            path: root.below(request.uri().path()),
            parameters: Parameters::read(request.uri().query().unwrap_or_default()),
            headers: RequestHeaders::read(request.headers()),
            context: requested_context(request),
            body: Body::read(request.body()),
            implied: &[],
        }
    }

    /// The form of `request`, the request of an expectation whose body holds the members `implied`, which the binding
    /// implies; its path is read below `root`.
    pub(super) fn expected(request: &Request<Bytes>, root: &Root, implied: &'static [&'static str]) -> CanonicalRequest {
        CanonicalRequest {
            implied,
            ..CanonicalRequest::of(request, root)
        }
    }

    /// Whether `received` matches this request, the request of an expectation, as closely as `strictness` asks.
    ///
    /// The `@context` is equal at every strictness: the terms of the parameters and of the body mean what it expands
    /// them to (clause 6.3.5), so the same text in another `@context` is another request.
    pub(super) fn is_matched_by(&self, received: &CanonicalRequest, strictness: Strictness) -> bool {
        self.method == received.method
            && self.path.is_some()
            && self.path == received.path
            && self.context == received.context
            && self.parameters.is_matched_by(&received.parameters, strictness)
            && self.headers.is_matched_by(&received.headers, strictness)
            && self.body.is_matched_by(&received.body, strictness, self.implied)
    }
}
