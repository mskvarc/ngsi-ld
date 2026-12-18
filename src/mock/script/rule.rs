//! An expectation as a script keeps it: the request it matches, the answers it gives and the calls it took.

use crate::mock::{Calls, Strictness, UnmetExpectation, answer::encoded::EncodedAnswer, calls::CallCount, canonical::CanonicalRequest};
use bytes::Bytes;
use http::{Method, Request, Uri};

/// An expectation rendered and written: the request it matches, in the form it is compared in, and its answers.
#[derive(Debug)]
pub(in crate::mock) struct Rule {
    /// The position of the expectation in the script.
    index: usize,
    /// The method of the request of the expectation, as reported when it is unmet.
    method: Method,
    /// The URI of the request of the expectation, as reported when it is unmet.
    uri: Uri,
    /// The request of the expectation, in the form it is compared in.
    expected: CanonicalRequest,
    /// How many calls it answers.
    calls: Calls,
    /// How closely a request must follow it.
    strictness: Strictness,
    /// The calls it took.
    taken: CallCount,
    /// The answer of the first call.
    first: EncodedAnswer,
    /// The answers of the following calls, in turn; the last one repeats.
    then: Vec<EncodedAnswer>,
}

impl Rule {
    /// The rule of the expectation at `index`, whose request is `request` and `expected` its form, and its answers.
    pub(in crate::mock) fn new(
        index: usize,
        expected: CanonicalRequest,
        request: &Request<Bytes>,
        calls: Calls,
        strictness: Strictness,
        first: EncodedAnswer,
        then: Vec<EncodedAnswer>,
    ) -> Rule {
        Rule {
            index,
            // The rule outlives the request it was rendered as; it keeps the method and URI it reports.
            method: request.method().clone(),
            uri: request.uri().clone(),
            expected,
            calls,
            strictness,
            taken: CallCount::default(),
            first,
            then,
        }
    }

    /// The answer to `received` when it matches the expectation and the expectation has a call left, which it
    /// takes.
    pub(super) fn take(&self, received: &CanonicalRequest) -> Option<&EncodedAnswer> {
        if !self.expected.is_matched_by(received, self.strictness) {
            return None;
        }
        self.taken.reserve(self.calls).map(|call| self.answer(call))
    }

    /// The answer of call `call`, the first being 0: the answers in turn, the last one repeating.
    fn answer(&self, call: u64) -> &EncodedAnswer {
        match call.checked_sub(1) {
            None => &self.first,
            Some(later) => usize::try_from(later)
                .ok()
                .and_then(|later| self.then.get(later))
                .or_else(|| self.then.last())
                .unwrap_or(&self.first),
        }
    }

    /// The report of the expectation when it was not called as often as it asks.
    pub(super) fn unmet(&self) -> Option<UnmetExpectation> {
        let taken = self.taken.taken();
        (!self.calls.is_met_by(taken)).then(|| {
            // The report outlives the script it is read from; it keeps its own method and URI.
            UnmetExpectation::new(self.index, self.method.clone(), self.uri.clone(), self.calls, taken)
        })
    }
}
