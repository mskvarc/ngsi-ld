use crate::model::{BaseDirection, TaggedString, Value, value::string_object::StringObject};
use endonym::tag::LanguageTag;
use indexmap::IndexMap;
use jstrict::Value as Json;
use pretty_assertions::assert_eq;
use std::collections::HashSet;

fn tag(text: &str) -> LanguageTag {
    text.parse().unwrap()
}

/// The tagged string the value object `text` holds, read as a value object holding a string is.
fn read(text: &str) -> Option<TaggedString> {
    let Json::Object(object) = text.parse::<Json>().unwrap() else {
        panic!("expected an object: {text}")
    };
    StringObject::read(&object).and_then(TaggedString::from_object)
}

#[test]
fn a_tagged_string_holds_its_text_language_and_direction() {
    let tagged = TaggedString::new("x", tag("ar")).with_direction(BaseDirection::Rtl);
    assert_eq!(
        (tagged.text(), tagged.language(), tagged.direction()),
        ("x", Some(&tag("ar")), Some(BaseDirection::Rtl))
    );
    let directed = TaggedString::directed("x", BaseDirection::Ltr);
    assert_eq!((directed.language(), directed.direction()), (None, Some(BaseDirection::Ltr)));
    assert_eq!(directed.with_direction(BaseDirection::Rtl).direction(), Some(BaseDirection::Rtl));
}

#[test]
fn a_tagged_string_is_written_as_a_value_object_with_value_language_and_direction_in_that_order() {
    for (tagged, written) in [
        (TaggedString::new("x", tag("fr")), r#"{"@value":"x","@language":"fr"}"#),
        (TaggedString::directed("x", BaseDirection::Rtl), r#"{"@value":"x","@direction":"rtl"}"#),
        (
            TaggedString::new("x", tag("ar")).with_direction(BaseDirection::Rtl),
            r#"{"@value":"x","@language":"ar","@direction":"rtl"}"#,
        ),
    ] {
        assert_eq!(Value::from(tagged).to_string(), written);
    }
}

#[test]
fn a_value_object_reads_as_the_tagged_string_it_holds_in_any_member_order() {
    assert_eq!(read(r#"{"@language":"fr","@value":"x"}"#), Some(TaggedString::new("x", tag("fr"))));
    assert_eq!(
        read(r#"{"@direction":"rtl","@value":"x"}"#),
        Some(TaggedString::directed("x", BaseDirection::Rtl))
    );
    assert_eq!(
        read(r#"{"@direction":"rtl","@language":"ar","@value":"x"}"#),
        Some(TaggedString::new("x", tag("ar")).with_direction(BaseDirection::Rtl))
    );
}

/// A value object with neither a language nor a base direction is the plain string, never a tagged one.
#[test]
fn a_value_object_with_no_tag_is_no_tagged_string() {
    assert_eq!(read(r#"{"@value":"x"}"#), None);
}

/// JSON-LD 1.1 API section 5.1.2 step 13.4.8 keeps a language that is no well-formed tag; no tag holds it.
#[test]
fn a_value_object_whose_language_is_no_well_formed_tag_is_no_tagged_string() {
    for text in [
        r#"{"@value":"x","@language":"not a tag"}"#,
        r#"{"@value":"x","@language":""}"#,
        r#"{"@value":"x","@language":"en-","@direction":"ltr"}"#,
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn the_language_keeps_its_spelling_and_compares_case_insensitively() {
    let upper = TaggedString::new("x", tag("EN-us"));
    assert_eq!(upper.language().map(LanguageTag::as_str), Some("EN-us"));
    assert_eq!(Value::from(upper.clone()).to_string(), r#"{"@value":"x","@language":"EN-us"}"#);
    let lower = TaggedString::new("x", tag("en-US"));
    assert_eq!(upper, lower);
    assert_eq!(HashSet::from([upper, lower]).len(), 1);
}

#[test]
fn the_text_and_the_direction_are_part_of_the_value() {
    let french = TaggedString::new("x", tag("fr"));
    assert_ne!(french, TaggedString::new("X", tag("fr")));
    assert_ne!(french, french.clone().with_direction(BaseDirection::Ltr));
    assert_ne!(Value::from(french), Value::from("x"));
}

#[test]
fn a_base_direction_is_ltr_or_rtl() {
    assert_eq!("ltr".parse::<BaseDirection>().unwrap(), BaseDirection::Ltr);
    assert_eq!("rtl".parse::<BaseDirection>().unwrap(), BaseDirection::Rtl);
    assert_eq!(BaseDirection::Rtl.to_string(), "rtl");
    for text in ["LTR", "up", ""] {
        assert!(text.parse::<BaseDirection>().is_err(), "{text}");
    }
}

/// A caller who builds the object member by member builds an object; only the reader takes the members for a tagged
/// string.
#[test]
fn an_object_built_from_the_members_of_a_value_object_is_an_object() {
    let built = Value::from(IndexMap::from([
        ("@value".to_owned(), Value::from("x")),
        ("@language".to_owned(), Value::from("fr")),
    ]));
    assert!(built.is_object());
    assert_eq!(built.to_string(), r#"{"@value":"x","@language":"fr"}"#);
    assert_ne!(built, Value::from(TaggedString::new("x", tag("fr"))));
}
