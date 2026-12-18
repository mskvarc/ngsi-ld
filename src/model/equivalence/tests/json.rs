//! Raw JSON: members by name, whatever their order, items in order, numbers by value (IETF RFC 8259).

use crate::model::{Equivalent, RawJson};

/// Whether the JSON texts `left` and `right` are equivalent, checked both ways.
fn equivalent(left: &str, right: &str) -> bool {
    let (left_json, right_json): (RawJson, RawJson) = (left.parse().unwrap(), right.parse().unwrap());
    let forth = left_json.equivalent(&right_json);
    assert_eq!(forth, right_json.equivalent(&left_json), "equivalence of {left} and {right} is not symmetric");
    forth
}

#[test]
fn members_compare_by_name_whatever_their_order() {
    assert!(equivalent(r#"{"a": 1, "b": {"c": [2.0, "x"]}}"#, r#"{"b": {"c": [2, "x"]}, "a": 1.0}"#));
    assert!(!equivalent(r#"{"a": 1, "b": 2}"#, r#"{"a": 1, "c": 2}"#));
    assert!(!equivalent(r#"{"a": 1}"#, r#"{"a": 1, "b": 2}"#));
}

#[test]
fn items_compare_in_order() {
    assert!(equivalent("[1, 2, 3]", "[1.0, 2, 3e0]"));
    assert!(!equivalent("[1, 2, 3]", "[3, 2, 1]"));
    assert!(!equivalent("[1, 2]", "[1, 2, 3]"));
}

#[test]
fn the_values_of_a_repeated_name_compare_in_their_order() {
    assert!(equivalent(r#"{"a": 1, "a": 2}"#, r#"{"a": 1.0, "a": 2}"#));
    assert!(!equivalent(r#"{"a": 1, "a": 2}"#, r#"{"a": 2, "a": 1}"#));
    assert!(!equivalent(r#"{"a": 1, "a": 1}"#, r#"{"a": 1, "b": 1}"#));
}

#[test]
fn fifty_thousand_values_of_one_repeated_name_are_compared_in_time_proportional_to_their_number() {
    let repeated = |spelling: &dyn Fn(usize) -> String| {
        format!(
            "{{{}}}",
            (0..50_000).map(|number| format!(r#""a": {}"#, spelling(number))).collect::<Vec<_>>().join(", ")
        )
    };
    let written = repeated(&|number| number.to_string());
    assert!(equivalent(&written, &repeated(&|number| format!("{number}.0"))));
    assert!(!equivalent(&written, &repeated(&|number| (49_999 - number).to_string())));
}

#[test]
fn values_of_different_kinds_are_not_equivalent() {
    assert!(equivalent("null", "null"));
    assert!(!equivalent("null", "false"));
    assert!(!equivalent(r#""4""#, "4"));
    assert!(!equivalent("[]", "{}"));
    assert!(!equivalent(r#""Overstay""#, r#""overstay""#));
}
