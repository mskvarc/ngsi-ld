//! The equivalence of JSON numbers, read from their lexical forms.

use crate::model::{Equivalent, Number};

/// An integer is equivalent to the same integer however it is written, and a number with a fraction to every number
/// that rounds to the same IEEE 754 double: clause 4.5.2.2 has a broker hold a number as an integer or as a
/// floating-point number, depending on whether it has a non-zero fractional part, and lets it lose the insignificant
/// digits of the latter.
///
/// ```
/// use ngsi_ld::model::{Equivalent, Number};
///
/// let integer: Number = "4".parse()?;
/// assert!(integer.equivalent(&"4.0".parse()?));
/// assert!(integer.equivalent(&"0.4e1".parse()?));
/// let pi: Number = "3.14159265358979323846".parse()?;
/// assert!(pi.equivalent(&"3.141592653589793".parse()?));
/// assert!(!pi.equivalent(&"3.14".parse()?));
/// # Ok::<(), anyhow::Error>(())
/// ```
impl Equivalent for Number {
    fn equivalent(&self, other: &Self) -> bool {
        same_number(self.as_str(), other.as_str())
    }
}

/// Whether the JSON numbers written `left` and `right` are equivalent, as [`Number`] compares them.
pub(super) fn same_number(left: &str, right: &str) -> bool {
    match (Decimal::read(left), Decimal::read(right)) {
        (Some(left_value), Some(right_value)) => {
            left_value == right_value || (!(left_value.is_integer() && right_value.is_integer()) && same_double(left, right))
        }
        // An exponent beyond the range of an `i64` writes a number that rounds to a zero double, equivalent to every
        // other number that does, or to no finite double, equivalent only to the same text.
        (Some(_) | None, None) | (None, Some(_)) => left == right || same_double(left, right),
    }
}

/// Whether two JSON numbers round to the same finite double.
fn same_double(left: &str, right: &str) -> bool {
    match (left.parse::<f64>(), right.parse::<f64>()) {
        // Signed zeros are the same double.
        (Ok(left), Ok(right)) => left.is_finite() && (left.total_cmp(&right).is_eq() || (left == 0.0 && right == 0.0)),
        (Ok(_) | Err(_), Err(_)) | (Err(_), Ok(_)) => false,
    }
}

/// The sign of a non-zero number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sign {
    /// Greater than zero.
    Positive,
    /// Less than zero.
    Negative,
}

/// The value of a JSON number, `digits × 10^exponent` with its sign. The digits have neither a leading nor a trailing
/// zero, so two numbers have the same value exactly when their decimals are equal; zero has no digits, a positive
/// sign and the exponent 0.
#[derive(Debug, PartialEq, Eq)]
struct Decimal {
    /// The sign; positive for zero.
    sign: Sign,
    /// The significant digits.
    digits: String,
    /// The power of ten of the last significant digit.
    exponent: i64,
}

impl Decimal {
    /// Reads the lexical form of a JSON number (IETF RFC 8259 section 6); `None` when the exponent, once the fraction
    /// and the trailing zeros are counted in, leaves the range of an `i64`.
    fn read(lexical: &str) -> Option<Decimal> {
        let (sign, unsigned) = lexical
            .strip_prefix('-')
            .map_or((Sign::Positive, lexical), |unsigned| (Sign::Negative, unsigned));
        let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
            Some((mantissa, exponent)) => (mantissa, exponent.parse::<i64>().ok()?),
            None => (unsigned, 0),
        };
        let (integer, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let mut digits = String::with_capacity(integer.len() + fraction.len());
        digits.push_str(integer);
        digits.push_str(fraction);
        let significant_end = digits.trim_end_matches('0').len();
        let trailing_zeros = digits.len() - significant_end;
        digits.truncate(significant_end);
        let leading_zeros = digits.len() - digits.trim_start_matches('0').len();
        digits.drain(..leading_zeros);
        let exponent = exponent
            .checked_sub(i64::try_from(fraction.len()).ok()?)?
            .checked_add(i64::try_from(trailing_zeros).ok()?)?;
        Some(if digits.is_empty() {
            Decimal {
                sign: Sign::Positive,
                digits,
                exponent: 0,
            }
        } else {
            Decimal { sign, digits, exponent }
        })
    }

    /// Whether the value is an integer.
    const fn is_integer(&self) -> bool {
        self.digits.is_empty() || self.exponent >= 0
    }
}
