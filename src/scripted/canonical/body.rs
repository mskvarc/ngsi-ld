//! The body of a request, compared as JSON when it is JSON.

use crate::scripted::Strictness;
use bytes::Bytes;
use jstrict::{UnorderedPartialEq, Value as Json};
use std::str;

/// The body of a request: the JSON it holds, or its bytes when it is not JSON.
#[derive(Debug, Clone)]
pub(super) enum Body {
    /// A body that parses as JSON.
    Json(Json),
    /// Any other body, the empty one included.
    Raw(Bytes),
}

impl Body {
    /// Reads `body`.
    pub(super) fn read(body: &Bytes) -> Body {
        match str::from_utf8(body).ok().and_then(|text| text.parse::<Json>().ok()) {
            Some(json) => Body::Json(json),
            // The form outlives the request; the body is shared bytes, so its copy is a reference count.
            None => Body::Raw(body.clone()),
        }
    }

    /// Whether `received` matches this body, the body of an expectation, as closely as `strictness` asks: equal, or,
    /// when partial, a JSON subset of it. JSON values are compared without regard to the order of object members.
    pub(super) fn is_matched_by(&self, received: &Body, strictness: Strictness) -> bool {
        match (self, received) {
            (Body::Json(expected), Body::Json(received)) => match strictness {
                Strictness::Partial => is_subset(expected, received),
                Strictness::Exact => expected.unordered_eq(received),
            },
            (Body::Raw(expected), Body::Raw(received)) => expected == received,
            (Body::Json(_), Body::Raw(_)) | (Body::Raw(_), Body::Json(_)) => false,
        }
    }
}

/// Whether `expected` is a JSON subset of `received`: an object holds every member of the expected object, each
/// written once with a value of which the expected value is a subset; arrays and every other value are equal.
fn is_subset(expected: &Json, received: &Json) -> bool {
    match expected.as_object().zip(received.as_object()) {
        Some((expected, received)) => expected.iter().all(|entry| {
            received
                .get_unique(entry.key.as_str())
                .ok()
                .flatten()
                .is_some_and(|value| is_subset(&entry.value, value))
        }),
        None => expected.unordered_eq(received),
    }
}

#[cfg(test)]
mod tests {
    use crate::scripted::{Strictness, canonical::body::Body};
    use bytes::Bytes;

    /// Whether the received body `received` matches the expected `expected` as closely as `strictness` asks.
    fn matches(expected: &'static str, received: &'static str, strictness: Strictness) -> bool {
        Body::read(&Bytes::from_static(expected.as_bytes())).is_matched_by(&Body::read(&Bytes::from_static(received.as_bytes())), strictness)
    }

    #[test]
    fn an_object_is_a_subset_of_one_holding_more_members() {
        let expected = r#"{"speed":{"type":"Property","value":80}}"#;
        let received = r#"{"brand":{"type":"Property","value":"Mercedes"},"speed":{"value":80,"type":"Property","observedAt":"2024-05-01T10:00:00Z"}}"#;
        assert!(matches(expected, received, Strictness::Partial));
        assert!(!matches(expected, received, Strictness::Exact));
    }

    #[test]
    fn a_member_with_another_value_is_no_subset() {
        assert!(!matches(r#"{"speed":80}"#, r#"{"speed":81}"#, Strictness::Partial));
        assert!(!matches(r#"{"speed":80}"#, r#"{"brand":"Mercedes"}"#, Strictness::Partial));
    }

    #[test]
    fn arrays_are_equal_or_no_subset() {
        assert!(matches(r#"[{"id":"a"},{"id":"b"}]"#, r#"[{"id":"a"},{"id":"b"}]"#, Strictness::Partial));
        assert!(!matches(r#"[{"id":"a"}]"#, r#"[{"id":"a"},{"id":"b"}]"#, Strictness::Partial));
        assert!(!matches(r#"[{"id":"a"},{"id":"b"}]"#, r#"[{"id":"b"},{"id":"a"}]"#, Strictness::Partial));
        assert!(!matches(r#"{"ids":["a"]}"#, r#"{"ids":["a","b"]}"#, Strictness::Partial));
    }

    #[test]
    fn a_number_is_compared_as_written() {
        assert!(!matches(r#"{"speed":80}"#, r#"{"speed":80.0}"#, Strictness::Partial));
        assert!(matches(r#"{"speed":80.0}"#, r#"{"speed":80.0}"#, Strictness::Exact));
    }

    #[test]
    fn member_order_does_not_matter() {
        assert!(matches(r#"{"a":1,"b":2}"#, r#"{"b":2,"a":1}"#, Strictness::Exact));
    }

    #[test]
    fn a_member_written_twice_matches_nothing() {
        assert!(!matches(r#"{"a":1}"#, r#"{"a":1,"a":1}"#, Strictness::Partial));
    }

    #[test]
    fn a_body_that_is_not_json_is_compared_as_bytes() {
        assert!(matches("speed is 80", "speed is 80", Strictness::Exact));
        assert!(!matches(r#"{"speed":80}"#, "speed is 80", Strictness::Partial));
        assert!(matches("", "", Strictness::Exact));
        assert!(!matches("", r#"{"speed":80}"#, Strictness::Partial));
    }
}
