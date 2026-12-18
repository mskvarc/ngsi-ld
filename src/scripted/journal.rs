//! The requests a script or remote contexts answered, in the order they were received.

use crate::scripted::UnmatchedRequest;
use bytes::Bytes;
use http::Request;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Whether a request was answered with what was scripted for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::scripted) enum Matching {
    /// An expectation matched it, or a document was served at its path, and answered it.
    Matched,
    /// Nothing scripted answered it.
    Unmatched,
}

/// A request answered, as it was received.
#[derive(Debug)]
struct Entry {
    /// The request.
    request: Request<Bytes>,
    /// Whether what was scripted answered it.
    matching: Matching,
}

/// The requests answered, in the order received.
#[derive(Debug, Default)]
pub(in crate::scripted) struct Journal(Mutex<Vec<Entry>>);

impl Journal {
    /// Records `request`, which `matching` says whether what was scripted answered.
    pub(in crate::scripted) fn record(&self, request: &Request<Bytes>, matching: Matching) {
        // The journal outlives the request it is handed; the body is shared bytes, so its copy is a reference count.
        let request = request.clone();
        self.lock().push(Entry { request, matching });
    }

    /// Every request recorded, in the order received.
    pub(in crate::scripted) fn requests(&self) -> Vec<Request<Bytes>> {
        // The requests outlive the journal they are read from; each body is shared bytes, so its copy is a reference
        // count.
        self.lock().iter().map(|entry| entry.request.clone()).collect()
    }

    /// How many of the requests recorded `selected` picks.
    pub(in crate::scripted) fn count(&self, selected: impl Fn(&Request<Bytes>) -> bool) -> usize {
        self.lock().iter().filter(|entry| selected(&entry.request)).count()
    }

    /// The requests nothing scripted answered, in the order received.
    pub(in crate::scripted) fn unmatched(&self) -> Vec<UnmatchedRequest> {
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
