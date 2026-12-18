//! The requests a script answered, in the order it received them.

use crate::mock::UnmatchedRequest;
use bytes::Bytes;
use http::Request;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Whether an expectation matched a request the script answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Matching {
    /// An expectation matched it and answered it.
    Matched,
    /// No expectation matched it.
    Unmatched,
}

/// A request the script answered, as it received it.
#[derive(Debug)]
struct Entry {
    /// The request.
    request: Request<Bytes>,
    /// Whether an expectation matched it.
    matching: Matching,
}

/// The requests a script answered, in the order received.
#[derive(Debug, Default)]
pub(super) struct Journal(Mutex<Vec<Entry>>);

impl Journal {
    /// Records `request`, which `matching` says whether an expectation matched.
    pub(super) fn record(&self, request: &Request<Bytes>, matching: Matching) {
        // The journal outlives the request it is handed; the body is shared bytes, so its copy is a reference count.
        let request = request.clone();
        self.lock().push(Entry { request, matching });
    }

    /// Every request recorded, in the order received.
    pub(super) fn requests(&self) -> Vec<Request<Bytes>> {
        // The requests outlive the journal they are read from; each body is shared bytes, so its copy is a reference
        // count.
        self.lock().iter().map(|entry| entry.request.clone()).collect()
    }

    /// The requests no expectation matched, in the order received.
    pub(super) fn unmatched(&self) -> Vec<UnmatchedRequest> {
        self.lock()
            .iter()
            .filter(|entry| entry.matching == Matching::Unmatched)
            // The report outlives the journal it is read from; it keeps its own method and URI.
            .map(|entry| UnmatchedRequest::new(entry.request.method().clone(), entry.request.uri().clone()))
            .collect()
    }

    /// The entries, whatever thread panicked while it held them.
    fn lock(&self) -> MutexGuard<'_, Vec<Entry>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
