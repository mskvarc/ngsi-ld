#[cfg(feature = "http")]
use crate::model::null::holds_null;
use crate::model::{
    Attribute,
    AttributeKind,
    EntityId,
    LanguageMap,
    Lossless,
    NullMember,
    OneOrMany,
    Output,
    Relationship,
    SimplifiedValue,
    Value,
    VocabTerm,
    null::{NGSI_LD_NULL, check_language_map, check_object, check_object_list, check_value, check_value_list, check_vocab, is_null_value, is_plain_null},
};
use jstrict::Value as Json;
use pretty_assertions::assert_eq;
use strum::IntoEnumIterator;

fn value(json: &str) -> Value {
    Value::from_json(json.parse::<Json>().unwrap()).unwrap()
}

fn id(text: &str) -> EntityId {
    text.parse().unwrap()
}

#[test]
fn a_value_that_is_the_null_or_holds_it_as_a_member_at_any_depth_is_refused() {
    assert_eq!(check_value(&Value::from(NGSI_LD_NULL.as_str())), Err(NullMember::Value));
    assert_eq!(check_value(&value(r#"{"country":"urn:ngsi-ld:null"}"#)), Err(NullMember::ValueMember));
    assert_eq!(check_value(&value(r#"{"a":{"b":[1,{"c":"urn:ngsi-ld:null"}]}}"#)), Err(NullMember::ValueMember));
}

#[test]
fn a_value_holding_the_null_outside_an_object_member_is_kept() {
    assert_eq!(check_value(&value(r#"["urn:ngsi-ld:null"]"#)), Ok(()));
    assert_eq!(check_value(&Value::from("urn:ngsi-ld:other")), Ok(()));
}

#[test]
fn the_null_written_as_a_value_object_with_no_tag_is_the_null_at_any_depth() {
    assert_eq!(check_value(&value(r#"{"@value":"urn:ngsi-ld:null"}"#)), Err(NullMember::Value));
    assert_eq!(
        check_value(&value(r#"{"a":[{"b":{"@value":"urn:ngsi-ld:null"}}]}"#)),
        Err(NullMember::ValueMember)
    );
    assert_eq!(check_value_list(&[value(r#"{"@value":"urn:ngsi-ld:null"}"#)]), Err(NullMember::ValueList));
}

/// The NGSI-LD Null is a URI (clause 4.5.0), and a string that carries a language or a base direction is no URI.
#[test]
fn a_tagged_string_holding_the_text_of_the_null_is_no_null() {
    for tagged in [
        r#"{"@value":"urn:ngsi-ld:null","@language":"fr"}"#,
        r#"{"@value":"urn:ngsi-ld:null","@direction":"ltr"}"#,
    ] {
        assert_eq!(check_value(&value(tagged)), Ok(()), "{tagged}");
        assert_eq!(check_value(&value(&format!(r#"{{"a":{tagged}}}"#))), Ok(()), "{tagged}");
        assert_eq!(check_value_list(&[value(tagged)]), Ok(()), "{tagged}");
    }
}

/// Each Property value written with a JSON literal, and the verdict of clause 5.5.4 on it: the Null as the value of a
/// member of an object that is the Property value, at any depth through objects and arrays, is refused, wherever the
/// JSON comes from. A string in an array and a member name are no member value.
const JSON_LITERAL_VERDICTS: [(&str, Result<(), NullMember>); 12] = [
    (r#"{"@type":"@json","@value":"urn:ngsi-ld:null"}"#, Err(NullMember::ValueMember)),
    (r#"{"@type":"@json","@value":{"a":"urn:ngsi-ld:null"}}"#, Err(NullMember::ValueMember)),
    (r#"{"@type":"@json","@value":{"a":[{"b":"urn:ngsi-ld:null"}]}}"#, Err(NullMember::ValueMember)),
    (r#"{"@type":"@json","@value":["urn:ngsi-ld:null"]}"#, Ok(())),
    (r#"{"@type":"@json","@value":{"urn:ngsi-ld:null":1}}"#, Ok(())),
    (r#"{"@type":"@json","@value":{"a":null}}"#, Ok(())),
    (r#"{"@type":"@json","@value":null}"#, Ok(())),
    (r#"{"json":"urn:ngsi-ld:null"}"#, Err(NullMember::ValueMember)),
    (r#"{"json":{"a":"urn:ngsi-ld:null"}}"#, Err(NullMember::ValueMember)),
    (r#"{"json":["urn:ngsi-ld:null"]}"#, Ok(())),
    (r#"{"@type":"@json","@value":"urn:ngsi-ld:null","@index":"i"}"#, Err(NullMember::ValueMember)),
    (r#"{"a":[{"@type":"@json","@value":{"b":"urn:ngsi-ld:null"}}]}"#, Err(NullMember::ValueMember)),
];

/// A literal is no Null as a whole, since the Property value is the Null only as the bare URI (clause 5.5.4), but what
/// it holds is checked as the member it is written as.
#[test]
fn a_json_literal_holding_the_null_as_a_member_value_is_refused_and_is_no_null_itself() {
    for (json, verdict) in JSON_LITERAL_VERDICTS {
        let read = value(json);
        assert_eq!(check_value(&read), verdict, "{json}");
        assert!(!is_null_value(&read), "{json}");
    }
}

/// A plain tree of `json`, which holds no JSON literal: the object, array and string of each level. A scalar that is
/// not a string stands for itself as a number, which no check reads.
fn plain(json: &Json) -> Value {
    match json {
        Json::Object(object) => Value::Object(object.iter().map(|entry| (entry.key.as_str().to_owned(), plain(&entry.value))).collect()),
        Json::Array(items) => Value::Array(items.iter().map(plain).collect()),
        Json::String(text) => Value::from(text.as_str()),
        Json::Null | Json::Boolean(_) | Json::Number(_) => Value::from(0),
    }
}

/// A value built and a value read from the same JSON text get the same verdict, whether the JSON is a literal or
/// objects and arrays.
#[test]
fn a_json_literal_gets_the_verdict_of_the_plain_objects_and_arrays_of_the_same_json() {
    for (json, verdict) in JSON_LITERAL_VERDICTS {
        let tree = plain(&json.parse::<Json>().unwrap());
        assert_eq!(check_value(&tree), verdict, "{json}");
    }
}

/// ETSI TS 104 175 clause 10.2.6.4 refuses a value only fragment that holds the NGSI-LD Null anywhere, the `json` of a
/// `JsonProperty` included, so a JSON literal is searched as that `json` is.
#[cfg(feature = "http")]
#[test]
fn a_value_only_fragment_finds_the_null_inside_a_json_literal_as_inside_raw_json() {
    for (literal, held) in [
        (r#"{"@type":"@json","@value":"urn:ngsi-ld:null"}"#, true),
        (r#"{"@type":"@json","@value":{"a":["urn:ngsi-ld:null"]}}"#, true),
        (r#"{"json":{"a":"urn:ngsi-ld:null"}}"#, true),
        (r#"{"@type":"@json","@value":{"urn:ngsi-ld:null":1}}"#, false),
        (r#"{"@type":"@json","@value":null}"#, false),
    ] {
        assert_eq!(holds_null(&value(literal)), held, "{literal}");
    }
}

#[test]
fn the_plain_null_of_json_is_the_bare_uri_or_a_value_object_with_no_tag() {
    for (text, null) in [
        (r#""urn:ngsi-ld:null""#, true),
        (r#"{"@value":"urn:ngsi-ld:null"}"#, true),
        (r#"{"@value":"urn:ngsi-ld:null","@language":"fr"}"#, false),
        (r#"{"@value":"urn:ngsi-ld:null","@index":"i"}"#, false),
        (r#"["urn:ngsi-ld:null"]"#, false),
    ] {
        assert_eq!(is_plain_null(&text.parse::<Json>().unwrap()), null, "{text}");
    }
}

#[test]
fn a_language_map_whose_default_text_is_the_null_is_refused() {
    let null = LanguageMap::try_from_pairs([("@none", NGSI_LD_NULL.as_str())]).unwrap();
    assert_eq!(check_language_map(&null), Err(NullMember::LanguageMap));
    let english = LanguageMap::try_from_pairs([("en", NGSI_LD_NULL.as_str())]).unwrap();
    assert_eq!(check_language_map(&english), Ok(()));
}

#[test]
fn the_list_shaped_payloads_are_refused_when_they_are_the_null_alone() {
    let null_term: VocabTerm = NGSI_LD_NULL.as_str().parse().unwrap();
    assert_eq!(check_vocab(&OneOrMany::one(null_term.clone())), Err(NullMember::Vocab));
    assert_eq!(check_vocab(&OneOrMany::try_from(vec![null_term, "x".parse().unwrap()]).unwrap()), Ok(()));
    assert_eq!(check_value_list(&[Value::from(NGSI_LD_NULL.as_str())]), Err(NullMember::ValueList));
    assert_eq!(check_value_list(&[Value::from(NGSI_LD_NULL.as_str()), Value::from(1)]), Ok(()));
    assert_eq!(check_object(&OneOrMany::one(id(NGSI_LD_NULL.as_str()))), Err(NullMember::Object));
    assert_eq!(
        check_object(&OneOrMany::try_from(vec![id(NGSI_LD_NULL.as_str())]).unwrap()),
        Err(NullMember::Object)
    );
    assert_eq!(check_object_list(&[id(NGSI_LD_NULL.as_str())]), Err(NullMember::ObjectList));
    assert_eq!(check_object_list(&[]), Ok(()));
}

fn attribute(json: &str) -> Attribute<Output> {
    Attribute::<Output>::parse(json, Lossless::Normalized).unwrap()
}

#[test]
fn the_deletion_record_of_every_kind_is_deleted() {
    for kind in AttributeKind::iter() {
        assert!(Attribute::deleted(kind).build().is_deleted(), "{kind}");
        let dated = Attribute::deleted(kind).deleted_at("2024-01-02T00:00:00Z".parse().unwrap()).build();
        assert!(dated.is_deleted(), "{kind} with deletedAt");
    }
    let previous: Attribute<Output> = Relationship::deleted().previous_object(id("urn:ngsi-ld:Person:Bob")).build().into();
    assert!(previous.is_deleted());
}

#[test]
fn a_deletion_read_from_a_notification_is_deleted_in_each_shape_clause_4_5_0_gives() {
    for json in [
        r#""urn:ngsi-ld:null""#,
        r#"{"type": "Property", "value": "urn:ngsi-ld:null", "previousValue": 80}"#,
        r#"{"type": "LanguageProperty", "languageMap": {"@none": "urn:ngsi-ld:null"}}"#,
        r#"{"type": "VocabProperty", "vocab": "urn:ngsi-ld:null"}"#,
        r#"{"type": "ListProperty", "valueList": ["urn:ngsi-ld:null"]}"#,
        r#"{"type": "JsonProperty", "json": "urn:ngsi-ld:null"}"#,
        r#"{"type": "Relationship", "object": "urn:ngsi-ld:null", "datasetId": "urn:ngsi-ld:dataset:gps"}"#,
        r#"{"type": "ListRelationship", "objectList": ["urn:ngsi-ld:null"]}"#,
    ] {
        assert!(attribute(json).is_deleted(), "{json}");
    }
}

#[test]
fn an_attribute_that_only_holds_the_null_somewhere_inside_its_payload_is_not_deleted() {
    for json in [
        r#"{"type": "Property", "value": 80}"#,
        r#"{"type": "Property", "value": {"country": "urn:ngsi-ld:null"}}"#,
        r#"{"type": "Property", "value": ["urn:ngsi-ld:null"]}"#,
        r#"{"type": "LanguageProperty", "languageMap": {"en": "urn:ngsi-ld:null"}}"#,
        r#"{"type": "ListProperty", "valueList": ["urn:ngsi-ld:null", 1]}"#,
        r#"{"type": "Relationship", "object": "urn:ngsi-ld:Person:Bob"}"#,
    ] {
        assert!(!attribute(json).is_deleted(), "{json}");
    }
}

#[test]
fn a_simplified_value_is_deleted_in_each_shape_the_null_takes_and_only_then() {
    let deleted = [
        SimplifiedValue::Value(Value::from(NGSI_LD_NULL.as_str())),
        SimplifiedValue::Value(value(r#"["urn:ngsi-ld:null"]"#)),
        SimplifiedValue::LanguageMap(LanguageMap::try_from_pairs([("@none", NGSI_LD_NULL.as_str())]).unwrap()),
        SimplifiedValue::Vocab(OneOrMany::one(NGSI_LD_NULL.as_str().parse().unwrap())),
    ];
    for value in &deleted {
        assert!(value.is_deleted(), "{value:?}");
    }
    let kept = [
        SimplifiedValue::Value(Value::from(55)),
        SimplifiedValue::Value(value(r#"{"country":"urn:ngsi-ld:null"}"#)),
        SimplifiedValue::Value(value(r#"["urn:ngsi-ld:null", 1]"#)),
        SimplifiedValue::LanguageMap(LanguageMap::try_from_pairs([("en", NGSI_LD_NULL.as_str())]).unwrap()),
    ];
    for value in &kept {
        assert!(!value.is_deleted(), "{value:?}");
    }
}
