//! ISO 8601 durations (NGSI-LD clause 4.5.19.1): the period of an aggregation (`aggrPeriodDuration`) and the
//! suggested lifetime of an entity map (`entityMapLifetime`).

use std::str::FromStr;
use tempora::{
    Unit,
    iso::{self, ParseError},
    lexical::SyntaxError,
};

/// Why a text is not a duration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
#[non_exhaustive]
pub enum DurationError {
    /// The text is not an ISO 8601 duration in the format with designators. A sign, a lowercase designator, weeks
    /// beside another unit, a fraction on a number other than the last and the alternative format are all refused
    /// here.
    #[error("a duration is an ISO 8601 duration")]
    Syntax {
        /// Where the text stops being a duration, and what could follow there.
        #[source]
        source: SyntaxError,
    },
    /// A number has more digits than a duration holds: its digits exceed 2^128 - 1, or it has more than 38 fractional
    /// digits.
    #[error("the number of {unit} is out of range")]
    OutOfRange {
        /// The unit of the number.
        unit: Unit,
    },
}

/// A duration, never negative.
///
/// It is an ISO 8601 duration in the format with designators, written `P[n]Y[n]M[n]DT[n]H[n]M[n]S` or `P[n]W` (NGSI-LD
/// clause 4.5.19.1); only the last number may have a fraction, after a full stop or a comma. Zero is a duration
/// (`PT0S`, `P0D`), which an aggregation reads as the whole time range of its temporal query.
///
/// The duration keeps its units as written, so `PT90M` is printed back as `PT90M`, not `PT1H30M`, and differs from
/// `PT1H30M`. It is printed in its canonical form: leading zeros and trailing fractional zeros are dropped, a comma
/// becomes a full stop, and zero, which has no unit left, is `PT0S`.
///
/// Each number is held exactly. The duration converts to and from a [`tempora::iso::Duration`], which gives each
/// component.
///
/// ```
/// use ngsi_ld::model::Duration;
///
/// let period: Duration = "PT4M".parse()?;
/// assert_eq!(period.to_string(), "PT4M");
/// assert_eq!("PT0,50S".parse::<Duration>()?.to_string(), "PT0.5S");
/// assert!("-PT1H".parse::<Duration>().is_err());
/// assert!("P1W2D".parse::<Duration>().is_err());
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, derive_more::Display, derive_more::From, derive_more::Into)]
#[display("{_0}")]
pub struct Duration(iso::Duration);

impl Duration {
    /// Whether the duration is zero.
    #[must_use]
    pub const fn is_zero(&self) -> bool {
        self.0.is_zero()
    }
}

// A derived parser would report tempora's error in place of a `DurationError`.
impl FromStr for Duration {
    type Err = DurationError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.parse().map(Duration).map_err(|error| match error {
            ParseError::Syntax(source) => DurationError::Syntax { source },
            ParseError::OutOfRange { unit } => DurationError::OutOfRange { unit },
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::model::{Duration, DurationError};
    use pretty_assertions::assert_eq;
    use tempora::{Decimal, Unit, iso};

    #[test]
    fn a_duration_round_trips_with_its_units() {
        for text in ["PT4M", "PT90M", "P3Y6M4DT12H30M5S", "P2W", "PT0S", "P1.5D", "PT0.5S", "P0.25Y"] {
            assert_eq!(text.parse::<Duration>().unwrap().to_string(), text);
        }
        assert!("PT0S".parse::<Duration>().unwrap().is_zero());
        assert!(!"PT1S".parse::<Duration>().unwrap().is_zero());
        assert_ne!("PT60M".parse::<Duration>().unwrap(), "PT1H".parse::<Duration>().unwrap());
    }

    #[test]
    fn a_duration_is_printed_in_its_canonical_form() {
        for (text, canonical) in [("P0D", "PT0S"), ("PT0,5S", "PT0.5S"), ("P01DT02H", "P1DT2H"), ("PT7.50S", "PT7.5S")] {
            assert_eq!(text.parse::<Duration>().unwrap().to_string(), canonical, "{text}");
        }
    }

    #[test]
    fn a_duration_converts_to_and_from_its_iso_8601_value() {
        let hours = iso::Duration::builder().hours(Decimal::from_integer(2)).build().unwrap();
        let duration = Duration::from(hours);
        assert_eq!(duration.to_string(), "PT2H");
        assert_eq!(iso::Duration::from(duration), hours);
    }

    #[test]
    fn a_signed_combined_lowercase_or_friendly_duration_is_a_syntax_error() {
        for (text, position) in [
            ("-PT1H", 0),
            ("P1W2D", 3),
            ("pt4m", 0),
            ("4 minutes", 0),
            ("P", 1),
            ("P1DT", 4),
            ("P1.5DT2H", 5),
            ("P0003-06-04T12:30:05", 5),
        ] {
            let error = text.parse::<Duration>().unwrap_err();
            assert!(
                matches!(error, DurationError::Syntax { source } if source.position() == position),
                "{text}: {error:?}"
            );
        }
    }

    #[test]
    fn a_number_with_too_many_digits_is_out_of_range() {
        let text = format!("PT{}S", "9".repeat(40));
        assert_eq!(text.parse::<Duration>(), Err(DurationError::OutOfRange { unit: Unit::Seconds }));
    }
}
