//! A document remote contexts serve: where it is served, and its answers in turn.

use crate::scripted::{Calls, answer::encoded::EncodedAnswer, canonical::path::Root, in_turn::InTurn};

/// Where a document is served, below the base URL of the remote contexts serving it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Location {
    /// The path whose percent-decoded segments below the base URL are these.
    At(Vec<Vec<u8>>),
    /// Every path below this prefix, and the prefix itself.
    Below(Root),
}

impl Location {
    /// Whether the document answers the path whose percent-decoded segments below the base URL are `segments`.
    fn covers(&self, segments: &[Vec<u8>]) -> bool {
        match self {
            Location::At(path) => path.as_slice() == segments,
            Location::Below(prefix) => prefix.holds(segments),
        }
    }
}

/// A document served: where, and its answers in turn.
#[derive(Debug)]
pub(super) struct Document {
    /// Where it is served.
    location: Location,
    /// Its answers, in turn, and the downloads that took them.
    answers: InTurn,
}

impl Document {
    /// The document served at `location` with `answers`.
    pub(super) const fn new(location: Location, answers: InTurn) -> Document {
        Document { location, answers }
    }

    /// Whether the document is served at `location`.
    pub(super) fn is_at(&self, location: &Location) -> bool {
        self.location == *location
    }

    /// The answer to the path whose percent-decoded segments below the base URL are `segments`, when the document is
    /// served there, which takes it.
    pub(super) fn take(&self, segments: &[Vec<u8>]) -> Option<&EncodedAnswer> {
        if !self.location.covers(segments) {
            return None;
        }
        self.answers.take(Calls::Any)
    }
}

#[cfg(test)]
mod tests {
    use crate::scripted::{
        answer::encoded::EncodedAnswer,
        canonical::path::Root,
        in_turn::InTurn,
        remote_contexts::document::{Document, Location},
    };
    use http::StatusCode;
    use pretty_assertions::assert_eq;

    fn segments(names: &[&str]) -> Vec<Vec<u8>> {
        names.iter().map(|name| name.as_bytes().to_vec()).collect()
    }

    fn served(location: Location) -> Document {
        Document::new(location, InTurn::new(EncodedAnswer::empty(StatusCode::OK), Vec::new()))
    }

    #[test]
    fn a_document_at_a_path_answers_that_path_alone() {
        let document = served(Location::At(segments(&["cars", "vehicle.jsonld"])));
        assert_eq!(
            document.take(&segments(&["cars", "vehicle.jsonld"])).map(EncodedAnswer::status),
            Some(StatusCode::OK)
        );
        assert!(document.take(&segments(&["cars", "vehicle.jsonld", ""])).is_none());
        assert!(document.take(&segments(&["cars"])).is_none());
        assert!(document.take(&segments(&["vehicle.jsonld"])).is_none());
    }

    #[test]
    fn a_document_below_a_prefix_answers_the_prefix_and_every_path_below_it() {
        let document = served(Location::Below(Root::from_segments(segments(&["cars", ""]))));
        for path in [&["cars"][..], &["cars", ""], &["cars", "1"], &["cars", "east", "2.jsonld"]] {
            assert!(document.take(&segments(path)).is_some(), "{path:?}");
        }
        assert!(document.take(&segments(&["cars-1"])).is_none());
        assert!(document.take(&segments(&["vans", "1"])).is_none());
    }

    #[test]
    fn a_document_is_at_the_location_it_was_served_at_alone() {
        let document = served(Location::At(segments(&["cars"])));
        assert!(document.is_at(&Location::At(segments(&["cars"]))));
        assert!(!document.is_at(&Location::Below(Root::from_segments(segments(&["cars"])))));
        assert!(!document.is_at(&Location::At(segments(&["vans"]))));
    }
}
