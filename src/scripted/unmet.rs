//! What [`Script::verify`](crate::scripted::Script::verify) reports: the expectations not called as often as they ask,
//! and the requests no expectation matched.

use crate::scripted::Calls;
use http::{Method, Uri};

/// Why a script was not used as scripted.
///
/// It lists every expectation that was not called as often as its [`Calls`] asks, and every request no expectation
/// matched, in the order they were received, unless the script tolerates them
/// ([`Unmatched::Tolerated`](crate::scripted::Unmatched::Tolerated)).
#[derive(Debug, Clone, PartialEq, Eq, Hash, thiserror::Error)]
#[error("{} unmet expectations and {} unmatched requests", .expectations.len(), .requests.len())]
pub struct Unmet {
    /// The expectations not called as often as they ask, in declaration order.
    expectations: Vec<UnmetExpectation>,
    /// The requests no expectation matched, in the order received.
    requests: Vec<UnmatchedRequest>,
}

impl Unmet {
    /// The report of `expectations` and `requests`.
    pub(crate) const fn new(expectations: Vec<UnmetExpectation>, requests: Vec<UnmatchedRequest>) -> Unmet {
        Unmet { expectations, requests }
    }

    /// The expectations not called as often as they ask, in declaration order.
    #[must_use]
    pub fn expectations(&self) -> &[UnmetExpectation] {
        &self.expectations
    }

    /// The requests no expectation matched, in the order received.
    #[must_use]
    pub fn requests(&self) -> &[UnmatchedRequest] {
        &self.requests
    }
}

/// An expectation that was not called as often as it asks.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UnmetExpectation {
    /// The position of the expectation in the script, the first being 0.
    index: usize,
    /// The method of the request of the expectation.
    method: Method,
    /// The URI of the request of the expectation.
    uri: Uri,
    /// How many calls the expectation asks for.
    calls: Calls,
    /// How many calls it answered.
    received: u64,
}

impl UnmetExpectation {
    /// The expectation at `index`, whose request is `method` on `uri`, which asks for `calls` and answered `received`.
    pub(crate) const fn new(index: usize, method: Method, uri: Uri, calls: Calls, received: u64) -> UnmetExpectation {
        UnmetExpectation {
            index,
            method,
            uri,
            calls,
            received,
        }
    }

    /// The position of the expectation in the script, the first being 0.
    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }

    /// The method of the request of the expectation.
    #[must_use]
    pub const fn method(&self) -> &Method {
        &self.method
    }

    /// The URI of the request of the expectation, as the request pipeline built it.
    #[must_use]
    pub const fn uri(&self) -> &Uri {
        &self.uri
    }

    /// How many calls the expectation asks for.
    #[must_use]
    pub const fn calls(&self) -> Calls {
        self.calls
    }

    /// How many calls it answered.
    #[must_use]
    pub const fn received(&self) -> u64 {
        self.received
    }
}

/// A request no expectation matched, answered with an `OperationNotSupported` problem.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UnmatchedRequest {
    /// The method received.
    method: Method,
    /// The URI received.
    uri: Uri,
}

impl UnmatchedRequest {
    /// The request of `method` on `uri`.
    pub(crate) const fn new(method: Method, uri: Uri) -> UnmatchedRequest {
        UnmatchedRequest { method, uri }
    }

    /// The method received.
    #[must_use]
    pub const fn method(&self) -> &Method {
        &self.method
    }

    /// The URI received, as the request carried it.
    #[must_use]
    pub const fn uri(&self) -> &Uri {
        &self.uri
    }
}
