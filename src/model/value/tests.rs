use crate::model::{
    BaseDirection,
    CoreDatatype,
    Datatype,
    DateTime,
    NotFinite,
    Number,
    NumberError,
    RawJson,
    TaggedString,
    TypedValue,
    Value,
    ValueError,
    VocabTerm,
};
use indexmap::IndexMap;
use jstrict::Value as Json;
use pretty_assertions::assert_eq;

fn parse(json: &str) -> Result<Value, ValueError> {
    Value::from_json(json.parse::<Json>().unwrap())
}

/// The raw JSON `json`.
fn raw(json: &str) -> RawJson {
    json.parse().unwrap()
}

/// The datatype and `@value` of value objects whose `@value` is no lexical form of their core datatype (clause
/// 4.6.3): a reduced date, a day February 2024 lacks, a time and a timestamp with an offset from UTC.
const ILL_TYPED: [(CoreDatatype, &str); 4] = [
    (CoreDatatype::Date, "2024-1-1"),
    (CoreDatatype::Date, "2024-02-30"),
    (CoreDatatype::Time, "08:00:00+01:00"),
    (CoreDatatype::DateTime, "2024-01-01T00:00:00+00:00"),
];

/// A value object as text, `@type` first.
fn value_object(datatype: CoreDatatype, lexical: &str) -> String {
    format!(r#"{{"@type":"{datatype}","@value":"{lexical}"}}"#)
}

/// The object of the two members `@type` and `@value`, holding text.
fn two_members(datatype: CoreDatatype, lexical: &str) -> Value {
    Value::from(IndexMap::from([
        ("@type".to_owned(), Value::from(datatype.to_string())),
        ("@value".to_owned(), Value::from(lexical)),
    ]))
}

/// An object of one member.
fn member(name: &str, value: Value) -> Value {
    Value::from(IndexMap::from([(name.to_owned(), value)]))
}

#[test]
fn a_number_keeps_its_lexical_form() {
    let value = parse("1.10").unwrap();
    assert_eq!(value.to_string(), "1.10");
}

#[test]
fn a_json_ld_value_object_is_a_typed_value_and_round_trips() {
    let json = r#"{"@type":"DateTime","@value":"2018-12-04T12:00:00Z"}"#;
    let value = parse(json).unwrap();
    assert_eq!(
        value,
        Value::Typed(TypedValue::try_new(CoreDatatype::DateTime, "2018-12-04T12:00:00Z").unwrap())
    );
    assert_eq!(value.to_string(), json);
}

#[test]
fn a_date_time_converts_into_the_typed_value_of_clause_c_6() {
    let observed: DateTime = "2018-12-04T12:00:00Z".parse().unwrap();
    assert_eq!(Value::from(observed).to_string(), r#"{"@type":"DateTime","@value":"2018-12-04T12:00:00Z"}"#);
}

#[test]
fn a_boolean_converts_into_a_boolean_value() {
    assert_eq!(Value::from(true), Value::Boolean(true));
    assert_eq!(Value::from(false).to_string(), "false");
    assert_eq!(Value::from(vec![true, false]).to_string(), "[true,false]");
}

#[test]
fn the_other_variants_convert_from_their_payload() {
    let typed = TypedValue::try_new(CoreDatatype::DateTime, "2018-12-04T12:00:00Z").unwrap();
    assert_eq!(Value::from(typed.clone()), Value::Typed(typed));
    assert_eq!(Value::from(Number::from(80)), Value::Number(Number::from(80)));
    let members = IndexMap::from([("city".to_owned(), Value::from("Berlin"))]);
    assert_eq!(Value::from(members).to_string(), r#"{"city":"Berlin"}"#);
}

#[test]
fn an_object_keeps_its_member_order() {
    let json = r#"{"street":"Pariser Platz","city":"Berlin","country":"Germany"}"#;
    assert_eq!(parse(json).unwrap().to_string(), json);
}

#[test]
fn null_is_rejected_at_any_depth() {
    assert!(matches!(parse("null"), Err(ValueError::Null)));
    assert!(matches!(parse(r#"{"a":[1,null]}"#), Err(ValueError::Null)));
}

#[test]
fn a_repeated_member_is_rejected() {
    assert!(matches!(parse(r#"{"a":1,"a":2}"#), Err(ValueError::DuplicateMember)));
}

#[test]
fn an_object_with_other_keyword_members_is_an_ordinary_object() {
    let value = parse(r#"{"@type":"DateTime","@value":"x","extra":1}"#).unwrap();
    assert!(value.is_object());
}

#[test]
fn numbers_convert_from_integers_and_finite_floats() {
    assert_eq!(Number::from(80).to_string(), "80");
    assert_eq!(Number::try_from(f64::NAN), Err(NotFinite::Nan));
}

#[test]
fn a_parsed_number_keeps_every_digit_of_its_lexical_form() {
    for text in [
        "0.1000000000000000055511151231257827",
        "18446744073709551616",
        "-9223372036854775809",
        "1.10",
        "6.02214076e23",
        "-0",
        "1E-400",
    ] {
        let number: Number = text.parse().unwrap();
        assert_eq!(number.as_str(), text);
        assert_eq!(Value::Number(number).to_string(), text);
    }
}

#[test]
fn a_parsed_number_beyond_the_range_of_an_i64_has_no_i64() {
    let number: Number = "18446744073709551616".parse().unwrap();
    assert_eq!(number.as_i64(), None);
}

#[test]
fn text_that_is_not_a_json_number_is_refused() {
    for text in ["", "01", "1.", ".5", "+1", "1e", "NaN", "Infinity", "0x10", " 1", "1 "] {
        assert_eq!(text.parse::<Number>(), Err(NumberError), "{text:?}");
    }
}

#[test]
fn a_number_that_is_not_finite_is_reported_by_its_class() {
    assert_eq!(Number::try_from(f64::INFINITY), Err(NotFinite::PositiveInfinity));
    assert_eq!(Number::try_from(f64::NEG_INFINITY), Err(NotFinite::NegativeInfinity));
    assert_eq!(NotFinite::Nan.to_string(), "NaN cannot be written as a JSON number");
    assert_eq!(NotFinite::PositiveInfinity.to_string(), "inf cannot be written as a JSON number");
    assert_eq!(NotFinite::NegativeInfinity.to_string(), "-inf cannot be written as a JSON number");
}

#[test]
fn a_core_typed_value_holds_a_lexical_form_of_its_datatype() {
    for (datatype, lexical) in [
        (CoreDatatype::DateTime, "2018-12-04T12:00:00Z"),
        (CoreDatatype::Date, "2018-12-04"),
        (CoreDatatype::Time, "12:00:00Z"),
    ] {
        let typed = TypedValue::try_new(datatype, lexical).unwrap();
        assert_eq!((typed.datatype(), typed.lexical()), (&Datatype::Core(datatype), lexical));
        let error = TypedValue::try_new(datatype, "yesterday").unwrap_err();
        assert_eq!(error.datatype, datatype);
    }
}

#[test]
fn a_datatype_term_naming_a_core_datatype_is_that_datatype() {
    let term: VocabTerm = "Date".parse().unwrap();
    assert_eq!(Datatype::from(term.clone()), Datatype::Core(CoreDatatype::Date));
    assert!(TypedValue::try_new(Datatype::Other(term), "not a date").is_err());
    let other: VocabTerm = "xsd:gYear".parse().unwrap();
    let typed = TypedValue::try_new(other.clone(), "2018").unwrap();
    assert_eq!(typed.datatype(), &Datatype::Other(other));
}

#[test]
fn an_ill_typed_value_object_reads_as_its_two_members_at_any_position_and_writes_them_back_as_given() {
    for (datatype, lexical) in ILL_TYPED {
        let literal = value_object(datatype, lexical);
        let object = || two_members(datatype, lexical);
        for (json, expected) in [
            (literal.clone(), object()),
            (format!("[{literal}]"), Value::from(vec![object()])),
            (format!(r#"{{"m":{literal}}}"#), member("m", object())),
            (format!(r#"{{"a":{{"b":{literal}}}}}"#), member("a", member("b", object()))),
        ] {
            let value = parse(&json).unwrap();
            assert_eq!(value, expected, "{json}");
            assert_eq!(value.to_string(), json);
        }
        assert!(!parse(&literal).unwrap().is_typed(), "{literal}");
    }
}

#[test]
fn an_ill_typed_value_object_keeps_the_spelling_and_the_order_of_its_members() {
    for json in [
        r#"{"type":"Date","@value":"2024-1-1"}"#,
        r#"{"@value":"08:00:00+01:00","@type":"Time"}"#,
        r#"{"@value":"2024-01-01T00:00:00+00:00","type":"DateTime"}"#,
    ] {
        let value = parse(json).unwrap();
        assert!(value.is_object(), "{json}");
        assert_eq!(value.to_string(), json);
    }
}

#[test]
fn a_value_object_in_the_lexical_form_of_its_core_datatype_stays_a_typed_value() {
    for (datatype, lexical) in [
        (CoreDatatype::Date, "2024-01-01"),
        (CoreDatatype::Time, "08:00:00Z"),
        (CoreDatatype::DateTime, "2024-01-01T00:00:00Z"),
        (CoreDatatype::DateTime, "2024-01-01T00:00:00.5Z"),
    ] {
        let json = value_object(datatype, lexical);
        let typed = || Value::Typed(TypedValue::try_new(datatype, lexical).unwrap());
        let value = parse(&json).unwrap();
        assert_eq!(value, typed(), "{json}");
        assert_eq!(value.to_string(), json);
        assert_eq!(parse(&format!("[{json}]")).unwrap(), Value::from(vec![typed()]));
    }
}

#[test]
fn a_comma_before_the_fraction_of_a_second_stays_a_typed_value_written_back_with_its_comma() {
    // Clause 4.6.3 lets a request write a comma, and clause 4.6.4 has a broker return a value as it was provided, so
    // a comma is the lexical form a response may carry back.
    for (datatype, lexical) in [(CoreDatatype::DateTime, "2024-01-01T00:00:00,5Z"), (CoreDatatype::Time, "08:00:00,5Z")] {
        let json = value_object(datatype, lexical);
        let value = parse(&json).unwrap();
        assert_eq!(value, Value::Typed(TypedValue::try_new(datatype, lexical).unwrap()), "{json}");
        assert_eq!(value.to_string(), json);
    }
}

#[test]
fn building_a_typed_value_of_a_core_datatype_still_refuses_what_is_no_lexical_form_of_it() {
    for (datatype, lexical) in ILL_TYPED {
        let error = TypedValue::try_new(datatype, lexical).unwrap_err();
        assert_eq!(error.datatype, datatype, "{lexical}");
        let term: VocabTerm = datatype.to_string().parse().unwrap();
        assert_eq!(TypedValue::try_new(term, lexical).unwrap_err().datatype, datatype, "{lexical}");
    }
}

#[test]
fn the_written_out_walks_keep_the_semantics_of_a_derive() {
    let value = parse(r#"{"a":[1,"x",true,{"@type":"Date","@value":"2018-12-04"}],"b":{"c":2}}"#).unwrap();
    let copy = value.clone();
    assert_eq!(copy, value);
    assert_eq!(copy.to_string(), value.to_string());
    // Objects compare as maps, whatever their member order; arrays compare in order.
    assert_eq!(parse(r#"{"a":1,"b":2}"#).unwrap(), parse(r#"{"b":2,"a":1}"#).unwrap());
    assert_ne!(parse("[1,2]").unwrap(), parse("[2,1]").unwrap());
    assert_ne!(parse("1").unwrap(), parse(r#""1""#).unwrap());
    assert_eq!(format!("{:?}", Value::from("x")), r#"Text("x")"#);
    assert_eq!(format!("{:?}", Value::Array(vec![Value::Boolean(true)])), "Array([Boolean(true)])");
}

#[test]
fn a_value_nested_100_000_levels_deep_is_read_written_copied_compared_and_dropped() {
    let depth = 100_000;
    let text = format!("{}1{}", r#"{"a":["#.repeat(depth), "]}".repeat(depth));
    let value = parse(&text).unwrap();
    let copy = value.clone();
    assert_eq!(copy, value);
    assert_eq!(copy.to_string(), text);
    assert!(format!("{copy:?}").starts_with("Object"));
}

#[test]
fn the_json_null_literal_is_the_json_literal_of_null_and_round_trips() {
    let literal = r#"{"@type":"@json","@value":null}"#;
    let value = parse(literal).unwrap();
    assert_eq!(value, Value::JsonLiteral(RawJson::null()));
    assert!(value.is_json_null());
    assert!(value.is_json_literal());
    assert_eq!(value.to_string(), literal);
    assert_eq!(parse(r#"{"@value":null,"@type":"@json"}"#).unwrap(), Value::JsonLiteral(RawJson::null()));
    assert_eq!(format!("{value:?}"), "JsonLiteral(RawJson(null))");
}

#[test]
fn only_the_json_literal_of_null_is_the_json_null_literal() {
    for literal in [r#"{"a":null}"#, "[null]", r#""null""#, "0", "false"] {
        assert!(!Value::JsonLiteral(raw(literal)).is_json_null(), "{literal}");
    }
    assert!(!Value::from("null").is_json_null());
}

#[test]
fn a_bare_null_and_a_null_beside_other_members_stay_refused() {
    assert!(matches!(parse("null"), Err(ValueError::Null)));
    assert!(matches!(parse(r#"{"@type":"@json","@value":null,"other":1}"#), Err(ValueError::Null)));
    assert!(matches!(parse(r#"{"@type":"Other","@value":null}"#), Err(ValueError::Null)));
    assert!(matches!(parse(r#"{"@type":"Date","@value":null}"#), Err(ValueError::Null)));
}

#[test]
fn the_json_null_literal_nests_in_an_array_and_an_object() {
    let literal = r#"{"@type":"@json","@value":null}"#;
    let json = format!(r#"{{"a":[{literal},1]}}"#);
    assert_eq!(parse(&json).unwrap().to_string(), json);
}

#[test]
fn a_json_literal_holds_its_value_as_written_and_round_trips_at_any_depth() {
    for held in [r#"{"a":1,"b":"urn:ngsi-ld:null"}"#, "[1,2]", r#""text""#, "5", r#"{"b":2,"a":1}"#] {
        let literal = format!(r#"{{"@type":"@json","@value":{held}}}"#);
        let value = parse(&literal).unwrap();
        assert_eq!(value, Value::JsonLiteral(raw(held)), "{literal}");
        assert_eq!(value.to_string(), literal);
        let nested = format!(r#"{{"a":[{literal},true]}}"#);
        let read = parse(&nested).unwrap();
        assert_eq!(read, member("a", Value::Array(vec![Value::JsonLiteral(raw(held)), Value::from(true)])));
        assert_eq!(read.to_string(), nested);
    }
}

/// W3C JSON-LD 1.1 section 4.2.2: "when used as the value of a JSON literal, a null value will be preserved".
#[test]
fn a_null_inside_a_json_literal_is_kept_at_any_depth() {
    for held in [r#"{"a":null}"#, "[1,null]", r#"{"a":{"b":[null,{"c":null}]}}"#] {
        let literal = format!(r#"{{"@type":"@json","@value":{held}}}"#);
        let value = parse(&literal).unwrap();
        assert_eq!(value, Value::JsonLiteral(raw(held)), "{literal}");
        assert!(!value.is_json_null(), "{literal}");
        assert_eq!(value.to_string(), literal);
    }
}

/// A caller builds a literal from the JSON it holds; an object of the two members is an object, written as given.
#[test]
fn a_json_literal_is_built_from_the_json_it_holds_and_not_from_its_two_members() {
    let read = parse(r#"{"@type":"@json","@value":{"a":1}}"#).unwrap();
    assert_eq!(read, Value::JsonLiteral(raw(r#"{"a":1}"#)));
    let members = Value::from(IndexMap::from([
        ("@type".to_owned(), Value::from("@json")),
        ("@value".to_owned(), member("a", Value::from(1))),
    ]));
    assert_eq!(members.to_string(), r#"{"@type":"@json","@value":{"a":1}}"#);
    assert_ne!(read, members);
}

#[test]
fn a_json_literal_spelled_with_the_term_type_reads_as_the_literal_and_writes_the_keyword() {
    let value = parse(r#"{"@value":{"a":null},"type":"@json"}"#).unwrap();
    assert_eq!(value, parse(r#"{"@type":"@json","@value":{"a":null}}"#).unwrap());
    assert_eq!(value.to_string(), r#"{"@type":"@json","@value":{"a":null}}"#);
}

/// JSON-LD 1.1 API section 5.1.2 steps 13.4.10 and 15.1: a value object holding a literal may carry a string
/// `@index`, whose `@value` holds the literal, any value (step 15.2).
#[test]
fn the_value_of_an_indexed_json_literal_is_the_literal_written_bare() {
    for (json, held) in [
        (r#"{"@type":"@json","@value":{"a":null},"@index":"i"}"#, r#"{"a":null}"#),
        (r#"{"@index":"i","type":"@json","@value":null}"#, "null"),
        (r#"{"@value":[{"@value":"x"}],"@index":"i","@type":"@json"}"#, r#"[{"@value":"x"}]"#),
    ] {
        let value = parse(json).unwrap();
        let Value::Object(members) = &value else {
            panic!("expected an object: {json}")
        };
        assert_eq!(members["@value"], Value::JsonLiteral(raw(held)), "{json}");
        assert_eq!(members["@index"], Value::from("i"), "{json}");
        assert_eq!(value.to_string(), json);
    }
}

/// The members of an indexed literal are decided on the strings they read as, so a string written as a value object
/// holding it is the same string for the reader and for the writer.
#[test]
fn an_indexed_literal_whose_type_or_index_is_a_string_value_object_reads_written_and_read_again_as_the_same_value() {
    for json in [
        r#"{"@type":"@json","@value":1,"@index":{"@value":"i"}}"#,
        r#"{"@type":{"@value":"@json"},"@value":1,"@index":"i"}"#,
    ] {
        let read = parse(json).unwrap();
        let Value::Object(members) = &read else {
            panic!("expected an object: {json}")
        };
        assert_eq!(members["@value"], Value::JsonLiteral(raw("1")), "{json}");
        assert_eq!(parse(&read.to_string()).unwrap(), read, "{json}");
    }
}

/// Beside `@type` `@json` and `@value`, a value object holds only a string `@index` (JSON-LD 1.1 API section 5.1.2,
/// steps 13.4.10 and 15.1); with anything else its `@value` is no literal.
#[test]
fn the_value_beside_an_index_that_is_no_string_or_another_member_is_read_as_a_value() {
    for json in [
        r#"{"@type":"@json","@value":{"a":null},"@index":5}"#,
        r#"{"@type":"@json","@value":{"a":null},"@index":"i","other":1}"#,
        r#"{"@type":"Date","@value":{"a":null},"@index":"i"}"#,
    ] {
        assert!(matches!(parse(json), Err(ValueError::Null)), "{json}");
    }
}

/// JSON-LD 1.1 API section 5.1.2 step 13.6: under a term mapped to `@json`, expansion wraps the value as a literal,
/// whatever it is, and compaction writes it bare (sections 6.1.2 step 7 and 6.3.2 step 7).
#[test]
fn a_member_a_core_term_maps_to_json_holds_any_json_as_a_literal() {
    for (json, term, held) in [
        (r#"{"json":{"a":null}}"#, "json", r#"{"a":null}"#),
        (r#"{"previousJson":[1,null]}"#, "previousJson", "[1,null]"),
        (r#"{"contextSourceExtras":null}"#, "contextSourceExtras", "null"),
        (r#"{"json":{"@type":"@json","@value":1}}"#, "json", r#"{"@type":"@json","@value":1}"#),
        (
            r#"{"problemDetails":{"type":"DateTime","@value":"2024-05-01T10:00:00Z"}}"#,
            "problemDetails",
            r#"{"type":"DateTime","@value":"2024-05-01T10:00:00Z"}"#,
        ),
    ] {
        let value = parse(json).unwrap();
        assert_eq!(value, member(term, Value::JsonLiteral(raw(held))), "{json}");
        assert_eq!(value.to_string(), json);
    }
}

/// A literal in a member that holds one bare is written bare; anywhere else it is written as its value object, and a
/// value that is no literal is written as itself in either.
#[test]
fn a_built_json_literal_is_written_bare_only_where_a_literal_is_held_bare() {
    let held = || Value::JsonLiteral(raw(r#"{"a":null}"#));
    for (built, written) in [
        (member("json", held()), r#"{"json":{"a":null}}"#),
        (member("other", held()), r#"{"other":{"@type":"@json","@value":{"a":null}}}"#),
        (Value::Array(vec![held()]), r#"[{"@type":"@json","@value":{"a":null}}]"#),
        (member("json", Value::from(1)), r#"{"json":1}"#),
        (
            Value::from(IndexMap::from([
                ("@type".to_owned(), Value::from("@json")),
                ("@value".to_owned(), held()),
                ("@index".to_owned(), Value::from("i")),
            ])),
            r#"{"@type":"@json","@value":{"a":null},"@index":"i"}"#,
        ),
        (
            Value::from(IndexMap::from([("@type".to_owned(), Value::from("@json")), ("@value".to_owned(), held())])),
            r#"{"@type":"@json","@value":{"@type":"@json","@value":{"a":null}}}"#,
        ),
    ] {
        assert_eq!(built.to_string(), written);
        let read = parse(written).unwrap();
        assert_eq!(read.to_string(), written);
    }
    assert_eq!(parse(r#"{"json":{"a":null}}"#).unwrap(), member("json", held()));
    assert_ne!(parse(r#"{"json":1}"#).unwrap(), member("json", Value::from(1)));
}

#[test]
fn a_value_object_spelled_with_the_term_type_reads_as_with_the_keyword_and_writes_the_keyword() {
    for (spelled, canonical) in [
        (r#"{"@value":null,"type":"@json"}"#, r#"{"@type":"@json","@value":null}"#),
        (r#"{"type":"@json","@value":null}"#, r#"{"@type":"@json","@value":null}"#),
        (r#"{"@value":"2018-12-04","type":"Date"}"#, r#"{"@type":"Date","@value":"2018-12-04"}"#),
        (
            r#"{"type":"DateTime","@value":"2018-12-04T12:00:00Z"}"#,
            r#"{"@type":"DateTime","@value":"2018-12-04T12:00:00Z"}"#,
        ),
    ] {
        let value = parse(spelled).unwrap();
        assert_eq!(value, parse(canonical).unwrap(), "{spelled}");
        assert_eq!(value.to_string(), canonical);
    }
    assert_eq!(parse(r#"{"@value":null,"type":"@json"}"#).unwrap(), Value::JsonLiteral(RawJson::null()));
}

#[test]
fn a_value_object_spelled_with_the_term_type_keeps_the_refusals_of_the_keyword() {
    assert!(matches!(parse(r#"{"type":"@json","@value":null,"other":1}"#), Err(ValueError::Null)));
    assert!(matches!(parse(r#"{"type":"Other","@value":null}"#), Err(ValueError::Null)));
    assert!(matches!(parse(r#"{"type":"@json","@type":"@json","@value":null}"#), Err(ValueError::Null)));
}

/// JSON-LD 1.1 API section 6.3.2 steps 4, 5 and 10: compaction under a default language or base direction writes a
/// string as a value object, at any depth of a Property value.
#[test]
fn a_value_object_holding_a_string_is_the_string_or_the_tagged_string_at_any_depth() {
    let french = || Value::from(TaggedString::new("y", "fr".parse().unwrap()));
    for (json, expected, written) in [
        (r#"{"@value":"x"}"#, Value::from("x"), r#""x""#),
        (r#"{"@value":"y","@language":"fr"}"#, french(), r#"{"@value":"y","@language":"fr"}"#),
        (r#"[{"@value":"x"}]"#, Value::from(vec!["x"]), r#"["x"]"#),
        (
            r#"{"a":{"@value":"x"},"b":[{"@value":"y","@language":"fr"}]}"#,
            Value::from(IndexMap::from([
                ("a".to_owned(), Value::from("x")),
                ("b".to_owned(), Value::Array(vec![french()])),
            ])),
            r#"{"a":"x","b":[{"@value":"y","@language":"fr"}]}"#,
        ),
    ] {
        let value = parse(json).unwrap();
        assert_eq!(value, expected, "{json}");
        assert_eq!(value.to_string(), written);
    }
}

#[test]
fn a_string_with_a_base_direction_is_a_tagged_string() {
    let value = parse(r#"{"@direction":"rtl","@value":"x"}"#).unwrap();
    assert_eq!(value, Value::from(TaggedString::directed("x", BaseDirection::Rtl)));
    assert_eq!(value.to_string(), r#"{"@value":"x","@direction":"rtl"}"#);
    assert_eq!(
        format!("{value:?}"),
        r#"TaggedString(TaggedString { text: "x", language: None, direction: Some(Rtl) })"#
    );
}

/// What a JSON literal holds is neither expanded nor compacted (JSON-LD 1.1 API section 5.1.2 step 15.2, and section
/// 6.1.2 step 12.6, which writes the `@value` of a value object as expanded).
#[test]
fn a_json_literal_holds_value_objects_as_written() {
    for (literal, held, written) in [
        (
            r#"{"@type":"@json","@value":{"a":{"@value":"x"}}}"#,
            r#"{"a":{"@value":"x"}}"#,
            r#"{"@type":"@json","@value":{"a":{"@value":"x"}}}"#,
        ),
        (
            r#"{"@value":[{"@value":"x","@language":"fr"}],"type":"@json"}"#,
            r#"[{"@value":"x","@language":"fr"}]"#,
            r#"{"@type":"@json","@value":[{"@value":"x","@language":"fr"}]}"#,
        ),
        (
            r#"{"@type":"@json","@value":{"t":{"@value":"2024-05-01T10:00:00Z","type":"DateTime"}}}"#,
            r#"{"t":{"@value":"2024-05-01T10:00:00Z","type":"DateTime"}}"#,
            r#"{"@type":"@json","@value":{"t":{"@value":"2024-05-01T10:00:00Z","type":"DateTime"}}}"#,
        ),
    ] {
        let value = parse(literal).unwrap();
        assert_eq!(value, Value::JsonLiteral(raw(held)), "{literal}");
        assert_eq!(value.to_string(), written);
    }
}

/// The Core `@context` maps these terms to `@json` and takes absolute precedence (clause 5.5.7), so what such a member
/// holds is a JSON literal, which compaction writes bare (JSON-LD 1.1 API sections 6.1.2 step 7 and 6.3.2 step 7).
#[test]
fn a_member_a_core_term_maps_to_json_holds_a_value_object_as_written_at_any_depth() {
    for term in ["json", "previousJson", "problemDetails", "contextSourceExtras"] {
        let held = r#"{"@value":"w","@language":"fr"}"#;
        let value = parse(&format!(r#"{{"a":[{{"{term}":{held},"b":{{"@value":"x"}}}}]}}"#)).unwrap();
        assert_eq!(value.to_string(), format!(r#"{{"a":[{{"{term}":{held},"b":"x"}}]}}"#));
        let Value::Object(outer) = &value else { panic!("expected an object") };
        let Some(Value::Array(items)) = outer.get("a") else {
            panic!("expected an array")
        };
        let Some(Value::Object(members)) = items.first() else {
            panic!("expected an object")
        };
        assert_eq!(members[term], Value::JsonLiteral(raw(held)), "{term}");
        assert_eq!(members["b"], Value::from("x"), "{term}");
    }
}

#[test]
fn an_object_with_a_type_member_and_no_value_keyword_stays_an_object() {
    let json = r#"{"type":"Date","value":"2018-12-04"}"#;
    let value = parse(json).unwrap();
    assert!(value.is_object());
    assert_eq!(value.to_string(), json);
}
