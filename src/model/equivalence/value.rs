//! The equivalence of timestamps, typed values and Property values.

use crate::model::{CoreDatatype, Datatype, DateTime, Equivalent, Time, TypedValue, Value, equivalence::same_entries, nesting::grow};
use std::str::FromStr;

/// Two timestamps are equivalent when they are the same instant, however many fraction digits each is written with
/// (clause 4.6.3).
///
/// ```
/// use ngsi_ld::model::{DateTime, Equivalent};
///
/// let written: DateTime = "2020-09-09T16:40:00.000Z".parse()?;
/// let answered: DateTime = "2020-09-09T16:40:00Z".parse()?;
/// assert_ne!(written, answered);
/// assert!(written.equivalent(&answered));
/// # Ok::<(), anyhow::Error>(())
/// ```
impl Equivalent for DateTime {
    fn equivalent(&self, other: &Self) -> bool {
        self.timestamp() == other.timestamp()
    }
}

/// Two times are equivalent when they are the same time of day, however many fraction digits each is written with
/// (clause 4.6.3).
impl Equivalent for Time {
    fn equivalent(&self, other: &Self) -> bool {
        self.time() == other.time()
    }
}

/// Two typed values are equivalent when they have the same datatype and their lexical forms write equivalent
/// timestamps or times, for the `DateTime` and `Time` datatypes, or are the same text, for any other datatype.
impl Equivalent for TypedValue {
    fn equivalent(&self, other: &Self) -> bool {
        self.datatype() == other.datatype()
            && match self.datatype() {
                Datatype::Core(CoreDatatype::DateTime) => same_lexical_value::<DateTime>(self.lexical(), other.lexical()),
                Datatype::Core(CoreDatatype::Time) => same_lexical_value::<Time>(self.lexical(), other.lexical()),
                Datatype::Core(CoreDatatype::Date) | Datatype::Other(_) => self.lexical() == other.lexical(),
            }
    }
}

/// Whether two lexical forms of `T` write equivalent values; the same text when either is not one.
fn same_lexical_value<T: FromStr + Equivalent>(lexical: &str, other: &str) -> bool {
    lexical
        .parse::<T>()
        .ok()
        .zip(other.parse::<T>().ok())
        .map_or(lexical == other, |(value, other)| value.equivalent(&other))
}

/// Two values are equivalent when they are of the same kind and hold equivalent numbers, typed values and JSON
/// literals: an array's items in order, an object's members by name.
// Each level of nesting is compared on a stack that grows with the depth, as `==` compares it.
impl Equivalent for Value {
    fn equivalent(&self, other: &Self) -> bool {
        grow(|| match (self, other) {
            (Self::Boolean(boolean), Self::Boolean(other)) => boolean == other,
            (Self::Number(number), Self::Number(other)) => number.equivalent(other),
            (Self::Text(text), Self::Text(other)) => text == other,
            (Self::Array(items), Self::Array(others)) => items.equivalent(others),
            (Self::Object(members), Self::Object(others)) => same_entries(members, others),
            (Self::Typed(typed), Self::Typed(other)) => typed.equivalent(other),
            (Self::TaggedString(tagged), Self::TaggedString(other)) => tagged == other,
            (Self::JsonLiteral(literal), Self::JsonLiteral(other)) => literal.equivalent(other),
            (
                Self::Boolean(_)
                | Self::Number(_)
                | Self::Text(_)
                | Self::Array(_)
                | Self::Object(_)
                | Self::Typed(_)
                | Self::TaggedString(_)
                | Self::JsonLiteral(_),
                Self::Boolean(_)
                | Self::Number(_)
                | Self::Text(_)
                | Self::Array(_)
                | Self::Object(_)
                | Self::Typed(_)
                | Self::TaggedString(_)
                | Self::JsonLiteral(_),
            ) => false,
        })
    }
}
