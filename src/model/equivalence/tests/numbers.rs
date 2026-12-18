//! Numbers: integers by value, numbers with a fraction by the double they round to (clause 4.5.2.2).

use crate::model::{Equivalent, Number};

/// Whether the numbers written `left` and `right` are equivalent, checked both ways.
fn equivalent(left: &str, right: &str) -> bool {
    let (left_number, right_number): (Number, Number) = (left.parse().unwrap(), right.parse().unwrap());
    let forth = left_number.equivalent(&right_number);
    assert_eq!(
        forth,
        right_number.equivalent(&left_number),
        "equivalence of {left} and {right} is not symmetric"
    );
    forth
}

#[test]
fn an_integer_is_equivalent_to_the_same_integer_however_it_is_written() {
    for spelling in ["4", "4.0", "4.000", "4e0", "4E+0", "40e-1", "0.4e1", "0.04E2", "400e-2"] {
        assert!(equivalent("4", spelling), "{spelling}");
    }
    assert!(!equivalent("4", "5"));
    assert!(!equivalent("4", "40"));
}

#[test]
fn zero_is_equivalent_to_zero_whatever_its_sign_and_exponent() {
    for spelling in ["0", "-0", "0.0", "-0.0", "0e5", "-0E-5", "0.000e100"] {
        assert!(equivalent("0", spelling), "{spelling}");
    }
}

#[test]
fn integers_compare_exactly_beyond_the_precision_of_a_double() {
    assert!(equivalent("123456789012345678901234567890", "1.2345678901234567890123456789e29"));
    assert!(!equivalent("123456789012345678901234567890", "123456789012345678901234567891"));
    assert!(!equivalent("9007199254740993", "9007199254740992"));
    assert!(equivalent("1e400", "10e399"));
    assert!(!equivalent("1e400", "2e400"));
}

#[test]
fn a_number_with_a_fraction_is_equivalent_to_every_number_that_rounds_to_the_same_double() {
    assert!(equivalent("0.10", "0.1"));
    assert!(equivalent("3.14159265358979323846", "3.141592653589793"));
    assert!(equivalent("4", "4.0000000000000001"));
    assert!(equivalent("1e-400", "0"));
    assert!(equivalent("1e-400", "-0.0"));
    assert!(!equivalent("0.1", "0.2"));
    assert!(!equivalent("4", "4.5"));
    assert!(!equivalent("3.14", "3.141592653589793"));
}

#[test]
fn numbers_of_opposite_signs_are_not_equivalent() {
    assert!(!equivalent("4", "-4"));
    assert!(!equivalent("0.5", "-0.5"));
    assert!(!equivalent("1e400", "-1e400"));
}

#[test]
fn an_exponent_beyond_an_i64_rounds_to_zero_or_matches_only_its_own_text() {
    assert!(equivalent("1e-99999999999999999999", "0"));
    assert!(equivalent("1e99999999999999999999", "1e99999999999999999999"));
    assert!(!equivalent("1e99999999999999999999", "2e99999999999999999999"));
    assert!(!equivalent("1e99999999999999999999", "1e400"));
}
