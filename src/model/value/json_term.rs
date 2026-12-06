//! The terms the Core `@context` maps to `@json`: a member with one of these names holds a JSON literal.
//!
//! The Core `@context` is protected and takes absolute precedence (NGSI-LD clause 5.5.7), so a member of that name in
//! an object that is a Property value is that Core term. JSON-LD expansion wraps its value as a JSON literal without
//! expanding it, and compaction writes the literal back bare (JSON-LD 1.1 API sections 5.1.2 step 13.6 and 6.3.2 step
//! 8). What such a member holds is data: a value object in it is no compacted string.

use crate::model::ReservedMember;

/// `problemDetails`, which the Core `@context` maps to `@json`.
const PROBLEM_DETAILS: &str = "problemDetails";

/// `contextSourceExtras`, which the Core `@context` maps to `@json`.
const CONTEXT_SOURCE_EXTRAS: &str = "contextSourceExtras";

/// Whether the Core `@context` maps the term `name` to `@json`.
pub(super) fn is_json_literal_term(name: &str) -> bool {
    matches!(ReservedMember::find(name), Some(ReservedMember::Json | ReservedMember::PreviousJson)) || matches!(name, PROBLEM_DETAILS | CONTEXT_SOURCE_EXTRAS)
}

#[cfg(test)]
mod tests {
    use crate::model::{keyword::JSON, value::json_term::is_json_literal_term};
    use jstrict::Value as Json;
    use pretty_assertions::assert_eq;

    #[test]
    fn the_json_literal_terms_are_exactly_the_terms_the_core_context_maps_to_json() {
        let document: Json = include_str!("../../linked_data/core_context/ngsi-ld-core-context-v1.9.jsonld").parse().unwrap();
        let context = document.as_object().unwrap().get_unique("@context").unwrap().unwrap().as_object().unwrap();
        let mut mapped = 0;
        for entry in context {
            let maps_to_json = entry
                .value
                .as_object()
                .and_then(|definition| definition.get_unique("@type").ok().flatten())
                .is_some_and(|datatype| datatype.as_str() == Some(JSON));
            assert_eq!(is_json_literal_term(entry.key.as_str()), maps_to_json, "{}", entry.key.as_str());
            mapped += usize::from(maps_to_json);
        }
        assert_eq!(mapped, 4);
    }
}
