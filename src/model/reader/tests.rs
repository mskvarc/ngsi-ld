//! The shared member readers.

use crate::model::{
    DocumentError,
    DocumentErrorKind,
    JsonType,
    MemberError,
    Representation,
    reader::{array, bare_core_string, core_date_time, core_string, core_token, count, date_time, object, once, parse_json, string, token},
};
use jstrict::Value as Json;

/// The kind of an error, when there is one.
fn kind<T>(read: Result<T, DocumentError>) -> Option<DocumentErrorKind> {
    read.err().map(|error| error.kind)
}

/// JSON text, parsed.
fn json(text: &str) -> Json {
    text.parse().unwrap()
}

/// Whether `read` failed because `member` is not a string.
fn not_a_string<T>(read: Result<T, DocumentError>, member: &str) -> bool {
    matches!(
        kind(read),
        Some(DocumentErrorKind::Member(MemberError::WrongShape { member: found, expected: JsonType::String })) if found == member
    )
}

#[test]
fn rd_01_a_string_member_of_another_type_is_the_wrong_shape() {
    assert!(matches!(
        kind(string(Json::from(3), "description")),
        Some(DocumentErrorKind::Member(MemberError::WrongShape {
            member: "description",
            expected: JsonType::String,
        }))
    ));
}

#[test]
fn rd_02_a_count_is_a_whole_number_of_zero_or_more() {
    for text in ["-1", "1.5"] {
        let read = text.parse::<Json>().map(|json| kind(count(json, "entityCount")));
        assert!(
            matches!(
                read,
                Ok(Some(DocumentErrorKind::Member(MemberError::WrongShape {
                    member: "entityCount",
                    expected: JsonType::Count,
                })))
            ),
            "{text}"
        );
    }
    assert!(matches!(count::<DocumentErrorKind>(Json::from(0), "entityCount"), Ok(0)));
}

#[test]
fn rd_03_a_second_occurrence_of_a_member_is_refused() {
    let mut slot = Some(1);
    assert!(matches!(
        kind(once(&mut slot, "q", 2)),
        Some(DocumentErrorKind::Member(MemberError::DuplicateMember { member })) if member == "q"
    ));
    assert_eq!(slot, Some(1));
}

#[test]
fn rd_04_text_objects_and_arrays_are_checked() {
    assert!(matches!(kind(parse_json("{")), Some(DocumentErrorKind::Member(MemberError::NotJson))));
    assert!(matches!(
        kind(object(Json::Array(jstrict::Array::new()))),
        Some(DocumentErrorKind::Member(MemberError::NotAnObject))
    ));
    assert!(matches!(
        kind(array(Json::Object(jstrict::Object::new()))),
        Some(DocumentErrorKind::Member(MemberError::NotAnArray))
    ));
}

#[test]
fn rd_05_a_token_the_specification_does_not_list_is_refused() {
    assert!(matches!(
        kind(token::<Representation, _>(Json::from("maybe"), "format")),
        Some(DocumentErrorKind::Member(MemberError::InvalidToken { member: "format", found })) if found == "maybe"
    ));
}

/// JSON-LD 1.1 API section 6.3.2 steps 4, 5 and 10: under a default language or base direction, compaction writes a
/// string under a term with no type mapping as a value object, with the tag it was stored with if any. Expansion
/// takes any string as a language tag (section 5.1.2 step 13.4.8).
#[test]
fn rd_06_a_core_string_reads_a_string_or_a_value_object_holding_one_without_its_tag() {
    for text in [
        r#""CEL""#,
        r#"{"@value":"CEL"}"#,
        r#"{"@value":"CEL","@language":"fr"}"#,
        r#"{"@value":"CEL","@direction":"rtl"}"#,
        r#"{"@direction":"ltr","@language":"fr","@value":"CEL"}"#,
        r#"{"@value":"CEL","@language":"not a tag"}"#,
    ] {
        assert_eq!(core_string::<DocumentErrorKind>(json(text), "unitCode").ok().as_deref(), Some("CEL"), "{text}");
    }
    assert!(matches!(
        core_token::<Representation, DocumentErrorKind>(json(r#"{"@value":"keyValues","@language":"fr"}"#), "format"),
        Ok(Representation::Simplified)
    ));
}

/// JSON-LD 1.1 API section 5.1.2 steps 13.4.9 and 15: a base direction is `ltr` or `rtl`, and an `@type` makes the
/// value object a typed literal.
#[test]
fn rd_07_a_core_string_refuses_what_holds_no_plain_string_as_the_member_of_the_wrong_shape() {
    for text in [
        "5",
        "null",
        r#"["CEL"]"#,
        "{}",
        r#"{"@value":5}"#,
        r#"{"@value":null}"#,
        r#"{"@language":"fr"}"#,
        r#"{"@value":"CEL","@type":"X"}"#,
        r#"{"@value":"CEL","@index":"i"}"#,
        r#"{"@value":"CEL","other":1}"#,
        r#"{"@value":"CEL","@direction":"up"}"#,
        r#"{"@value":"CEL","@direction":null}"#,
        r#"{"@value":"CEL","@language":5}"#,
        r#"{"@value":"CEL","@language":null}"#,
        r#"{"@value":"CEL","@value":"CEL"}"#,
        r#"{"@value":"CEL","@language":"fr","@language":"fr"}"#,
    ] {
        assert!(not_a_string(core_string(json(text), "unitCode"), "unitCode"), "{text}");
    }
}

#[test]
fn rd_08_a_plain_string_refuses_a_value_object() {
    assert!(not_a_string(
        string(json(r#"{"@value":"urn:ngsi-ld:Vehicle:A4567"}"#), "datasetId"),
        "datasetId"
    ));
}

/// JSON-LD 1.1 API section 6.3.2 step 10: a string under a term with no type mapping is written as a value object
/// under a default language, a time among them; a term mapped to `DateTime` is compacted to the bare string.
#[test]
fn rd_09_a_core_timestamp_reads_a_value_object_and_a_typed_one_does_not() {
    let time = r#"{"@value":"2024-05-01T10:00:00Z","@language":"fr"}"#;
    let read = core_date_time::<DocumentErrorKind>(json(time), "time").unwrap();
    assert_eq!(read, date_time::<DocumentErrorKind>(json(r#""2024-05-01T10:00:00Z""#), "time").unwrap());
    assert!(not_a_string(date_time(json(time), "observedAt"), "observedAt"));
    assert!(not_a_string(
        core_date_time(json(r#"{"@value":"2024-05-01T10:00:00Z","@type":"DateTime"}"#), "time"),
        "time"
    ));
}

#[test]
fn rd_10_a_value_object_holding_a_string_is_spelled_bare_and_anything_else_is_kept() {
    assert_eq!(
        bare_core_string(json(r#"{"@value":"urn:ngsi-ld:null","@direction":"rtl"}"#)),
        json(r#""urn:ngsi-ld:null""#)
    );
    for text in [
        r#""urn:ngsi-ld:null""#,
        r#"{"@value":5}"#,
        r#"{"@value":"x","@type":"X"}"#,
        r#"{"type":"Point"}"#,
        "[1]",
    ] {
        assert_eq!(bare_core_string(json(text)), json(text), "{text}");
    }
}
