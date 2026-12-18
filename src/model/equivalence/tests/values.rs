//! Timestamps by instant, typed values by datatype and lexical value, Property values by kind (clauses 3.1 and 4.6.3).

use crate::model::{CoreDatatype, DateTime, Equivalent, Number, RawJson, Time, TypedValue, Value, VocabTerm};
use indexmap::IndexMap;

fn number(text: &str) -> Value {
    Value::Number(text.parse().unwrap())
}

fn object(members: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::Object(members.into_iter().map(|(name, value)| (name.to_owned(), value)).collect::<IndexMap<_, _>>())
}

#[test]
fn a_timestamp_is_equivalent_to_the_same_instant_written_with_other_fraction_digits() {
    let written: DateTime = "2020-09-09T16:40:00.000Z".parse().unwrap();
    for spelling in ["2020-09-09T16:40:00Z", "2020-09-09T16:40:00.0Z", "2020-09-09T16:40:00.000000Z"] {
        let answered: DateTime = spelling.parse().unwrap();
        assert_ne!(written, answered, "{spelling}");
        assert!(written.equivalent(&answered), "{spelling}");
    }
    assert!(!written.equivalent(&"2020-09-09T16:40:00.001Z".parse().unwrap()));
}

#[test]
fn a_time_is_equivalent_to_the_same_time_of_day_written_with_other_fraction_digits() {
    let written: Time = "12:00:04.500Z".parse().unwrap();
    assert!(written.equivalent(&"12:00:04.5Z".parse().unwrap()));
    assert!(!written.equivalent(&"12:00:04.6Z".parse().unwrap()));
}

#[test]
fn typed_timestamps_and_times_compare_by_value_and_other_typed_values_by_text() {
    let typed = |datatype: CoreDatatype, lexical: &str| TypedValue::try_new(datatype, lexical).unwrap();
    assert!(typed(CoreDatatype::DateTime, "2018-12-04T12:00:00.00Z").equivalent(&typed(CoreDatatype::DateTime, "2018-12-04T12:00:00Z")));
    assert!(typed(CoreDatatype::Time, "12:00:00.000Z").equivalent(&typed(CoreDatatype::Time, "12:00:00Z")));
    assert!(typed(CoreDatatype::Date, "2018-12-04").equivalent(&typed(CoreDatatype::Date, "2018-12-04")));
    assert!(!typed(CoreDatatype::DateTime, "2018-12-04T12:00:00Z").equivalent(&typed(CoreDatatype::DateTime, "2018-12-04T12:00:01Z")));
    let decimal: VocabTerm = "xsd:decimal".parse().unwrap();
    let foreign = |lexical: &str| TypedValue::try_new(decimal.clone(), lexical).unwrap();
    assert!(foreign("4.0").equivalent(&foreign("4.0")));
    assert!(!foreign("4.0").equivalent(&foreign("4")));
    assert!(!typed(CoreDatatype::Date, "2018-12-04").equivalent(&TypedValue::try_new(decimal, "2018-12-04").unwrap()));
}

#[test]
fn values_holding_equivalent_numbers_are_equivalent_and_arrays_keep_their_order() {
    let written = object([("level", number("4")), ("readings", Value::Array(vec![number("1.50"), number("2")]))]);
    let answered = object([("readings", Value::Array(vec![number("1.5"), number("2.0")])), ("level", number("4.0"))]);
    assert_ne!(written, answered);
    assert!(written.equivalent(&answered));
    let reordered = object([("level", number("4")), ("readings", Value::Array(vec![number("2"), number("1.5")]))]);
    assert!(!written.equivalent(&reordered));
    assert!(!object([("level", number("4"))]).equivalent(&written));
}

#[test]
fn values_of_different_kinds_are_not_equivalent() {
    assert!(!number("4").equivalent(&Value::Text("4".to_owned())));
    assert!(!Value::Array(vec![number("4")]).equivalent(&number("4")));
    assert!(!Value::Boolean(true).equivalent(&Value::JsonLiteral("true".parse().unwrap())));
    assert!(Value::Boolean(true).equivalent(&Value::Boolean(true)));
    assert!(!Value::Text("Mercedes".to_owned()).equivalent(&Value::Text("mercedes".to_owned())));
}

#[test]
fn a_json_literal_compares_as_raw_json() {
    let literal = |text: &str| Value::JsonLiteral(text.parse().unwrap());
    assert!(literal(r#"{"paid": 4.50, "currency": "EUR"}"#).equivalent(&literal(r#"{"currency": "EUR", "paid": 4.5}"#)));
    assert!(!literal(r#"{"paid": 4.50}"#).equivalent(&literal(r#"{"paid": 4.51}"#)));
}

#[test]
fn values_nested_a_hundred_thousand_levels_deep_are_compared() {
    let nested = |bottom: &str| (0..100_000).fold(number(bottom), |value, _| Value::Array(vec![value]));
    assert!(nested("4").equivalent(&nested("4.0")));
    assert!(!nested("4").equivalent(&nested("5")));
}

#[test]
fn a_number_value_compares_as_its_number() {
    let integer: Number = "80".parse().unwrap();
    assert!(Value::Number(integer).equivalent(&number("80.0")));
}

#[test]
fn a_json_literal_nested_a_hundred_thousand_levels_deep_is_compared() {
    let nested = |bottom: &str| -> RawJson { format!("{}{bottom}{}", "[".repeat(100_000), "]".repeat(100_000)).parse().unwrap() };
    assert!(nested("4").equivalent(&nested("4.0")));
    assert!(!nested("4").equivalent(&nested("5")));
}
