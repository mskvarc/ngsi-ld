//! The parameters of a query string, each value in the form it is compared in.
//!
//! The query string is split at `&`, each parameter at its first `=`, and every name and value is percent-decoded
//! (RFC 3986 section 2.1). A value of a query language, a date-time or a duration is parsed with its grammar and
//! printed again, so two spellings of one value compare equal; a value that does not parse is kept as text. A list
//! with no meaningful order compares as a set: a list of URIs is split at its literal commas before its items are
//! decoded, since a URI may hold an encoded comma, and a list of names or tokens is split after the decoding, since no
//! name or token holds a comma.

use crate::{
    http::QueryParameter,
    model::{DateTime, Duration},
    query::{SelectorType, language_filter::LanguageFilter, ordering::OrderBy, projection::Projection, q::Query, scope_query::ScopeQuery},
    scripted::Strictness,
};
use percent_encoding::percent_decode_str;
use std::{collections::BTreeSet, fmt::Display, str::FromStr};

/// The name of a parameter: one of the binding, or another name, kept as decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ParameterName {
    /// A parameter of the HTTP binding.
    Known(QueryParameter),
    /// A name the binding does not define, percent-decoded.
    Other(Vec<u8>),
}

/// The value of a parameter in the form it is compared in.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ParameterValue {
    /// A value read with the grammar of its parameter and printed again.
    Printed(String),
    /// The percent-decoded items of a list whose order has no meaning.
    Set(BTreeSet<Vec<u8>>),
    /// The percent-decoded value, for a parameter compared as written or a value that does not parse.
    Text(Vec<u8>),
}

/// The parameters of a query string, in the order received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Parameters(Vec<(ParameterName, ParameterValue)>);

impl Parameters {
    /// Reads `query`, the part of a URI after its `?`.
    pub(super) fn read(query: &str) -> Parameters {
        Parameters(
            query
                .split('&')
                .filter(|pair| !pair.is_empty())
                .map(|pair| {
                    let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
                    let name = name_of(name);
                    let value = value_of(&name, value);
                    (name, value)
                })
                .collect(),
        )
    }

    /// Whether `received` holds these parameters, the parameters of an expectation, as closely as `strictness` asks:
    /// each of these with an equal value, and, when exact, no other.
    pub(super) fn is_matched_by(&self, received: &Parameters, strictness: Strictness) -> bool {
        let expected_present = self.0.iter().all(|parameter| received.0.contains(parameter));
        match strictness {
            Strictness::Partial => expected_present,
            Strictness::Exact => expected_present && self.0.len() == received.0.len() && received.0.iter().all(|parameter| self.0.contains(parameter)),
        }
    }
}

/// The percent-decoded bytes of `raw`.
fn decode(raw: &str) -> Vec<u8> {
    percent_decode_str(raw).collect()
}

/// The name `raw` spells.
fn name_of(raw: &str) -> ParameterName {
    let decoded = decode(raw);
    match str::from_utf8(&decoded).ok().and_then(|name| name.parse().ok()) {
        Some(parameter) => ParameterName::Known(parameter),
        None => ParameterName::Other(decoded),
    }
}

/// The value `raw` of the parameter `name`, in the form it is compared in.
fn value_of(name: &ParameterName, raw: &str) -> ParameterValue {
    let ParameterName::Known(parameter) = name else {
        return ParameterValue::Text(decode(raw));
    };
    match parameter {
        QueryParameter::Q | QueryParameter::Csf => printed::<Query>(raw),
        QueryParameter::ScopeQ => printed::<ScopeQuery>(raw),
        QueryParameter::Type => printed::<SelectorType>(raw),
        QueryParameter::Pick | QueryParameter::Omit => printed::<Projection>(raw),
        QueryParameter::Lang => printed::<LanguageFilter>(raw),
        QueryParameter::OrderBy => printed::<OrderBy>(raw),
        QueryParameter::TimeAt | QueryParameter::EndTimeAt | QueryParameter::ObservedAt => printed::<DateTime>(raw),
        QueryParameter::AggrPeriodDuration | QueryParameter::EntityMapLifetime => printed::<Duration>(raw),
        QueryParameter::Id => ParameterValue::Set(raw.split(',').map(decode).collect()),
        QueryParameter::Attrs | QueryParameter::Options | QueryParameter::AggrMethods => {
            ParameterValue::Set(decode(raw).split(|&byte| byte == b',').map(<[u8]>::to_vec).collect())
        }
        QueryParameter::IdPattern
        | QueryParameter::Georel
        | QueryParameter::Geometry
        | QueryParameter::Coordinates
        | QueryParameter::Geoproperty
        | QueryParameter::GeometryProperty
        | QueryParameter::Format
        | QueryParameter::Limit
        | QueryParameter::Offset
        | QueryParameter::Count
        | QueryParameter::Local
        | QueryParameter::Join
        | QueryParameter::JoinLevel
        | QueryParameter::ContainedBy
        | QueryParameter::Collation
        | QueryParameter::OrderFrom
        | QueryParameter::OrderGeometry
        | QueryParameter::DatasetId
        | QueryParameter::EntityMap
        | QueryParameter::ExpandValues
        | QueryParameter::JsonKeys
        | QueryParameter::SplitEntities
        | QueryParameter::Timerel
        | QueryParameter::Timeproperty
        | QueryParameter::LastN
        | QueryParameter::FirstN
        | QueryParameter::OffsetN
        | QueryParameter::Drop
        | QueryParameter::Keep
        | QueryParameter::DeleteAll
        | QueryParameter::Details
        | QueryParameter::Kind
        | QueryParameter::Reload
        | QueryParameter::Core => ParameterValue::Text(decode(raw)),
    }
}

/// The value `raw` read as a `T` and printed again, or its decoded text when it is not one.
fn printed<T: FromStr + Display>(raw: &str) -> ParameterValue {
    let decoded = decode(raw);
    match str::from_utf8(&decoded).ok().and_then(|text| text.parse::<T>().ok()) {
        Some(value) => ParameterValue::Printed(value.to_string()),
        None => ParameterValue::Text(decoded),
    }
}

#[cfg(test)]
mod tests {
    use crate::scripted::{Strictness, canonical::parameters::Parameters};

    /// Whether the received query string `received` matches the expected `expected` as closely as `strictness` asks.
    fn matches(expected: &str, received: &str, strictness: Strictness) -> bool {
        Parameters::read(expected).is_matched_by(&Parameters::read(received), strictness)
    }

    #[test]
    fn a_value_is_percent_decoded() {
        assert!(matches("q=speed%3E50", "q=speed>50", Strictness::Exact));
        assert!(matches("format=concise", "format=%63oncise", Strictness::Exact));
        assert!(matches("ty%70e=Vehicle", "type=Vehicle", Strictness::Exact));
    }

    #[test]
    fn a_plus_is_a_literal_plus() {
        assert!(matches("idPattern=urn:a+b", "idPattern=urn:a%2Bb", Strictness::Exact));
        assert!(!matches("idPattern=urn:a+b", "idPattern=urn:a%20b", Strictness::Partial));
    }

    #[test]
    fn a_query_is_compared_as_printed_again() {
        assert!(matches("q=speed%3E50", "q=(speed>50)", Strictness::Exact));
        assert!(!matches("q=speed%3E50", "q=speed%3E60", Strictness::Partial));
    }

    #[test]
    fn the_order_of_the_alternatives_of_a_type_counts() {
        assert!(matches("type=Vehicle|Bus", "type=Vehicle%7CBus", Strictness::Exact));
        assert!(!matches("type=Vehicle|Bus", "type=Bus|Vehicle", Strictness::Partial));
    }

    #[test]
    fn a_representation_is_compared_as_written() {
        assert!(!matches("format=simplified", "format=keyValues", Strictness::Partial));
        assert!(!matches("format=simplified", "options=keyValues", Strictness::Partial));
    }

    #[test]
    fn a_date_time_is_compared_as_printed_again() {
        assert!(matches("timeAt=2018-08-01T12%3A00%3A00Z", "timeAt=2018-08-01T12:00:00Z", Strictness::Exact));
        assert!(!matches("timeAt=2018-08-01T12%3A00%3A00Z", "timeAt=2018-08-01T13:00:00Z", Strictness::Partial));
    }

    #[test]
    fn a_value_that_does_not_parse_is_compared_as_text() {
        assert!(matches("q=speed%3E%3E", "q=speed>>", Strictness::Exact));
        assert!(!matches("q=speed%3E50", "q=speed>>50", Strictness::Partial));
    }

    #[test]
    fn a_list_without_order_is_compared_as_a_set() {
        assert!(matches("attrs=a,b", "attrs=b,a", Strictness::Exact));
        assert!(matches("attrs=a,b", "attrs=b%2Ca", Strictness::Exact));
        assert!(matches("options=sysAttrs,keyValues", "options=keyValues,sysAttrs", Strictness::Exact));
        assert!(!matches("attrs=a,b", "attrs=a", Strictness::Partial));
    }

    #[test]
    fn a_list_of_ids_is_split_at_its_literal_commas_before_decoding() {
        assert!(matches("id=urn%3Aa,urn%3Ab%2Cc", "id=urn%3Ab%2Cc,urn:a", Strictness::Exact));
        assert!(!matches("id=urn%3Aa,urn%3Ab%2Cc", "id=urn%3Aa,urn%3Ab,c", Strictness::Partial));
    }

    #[test]
    fn partial_ignores_extra_parameters_and_exact_does_not() {
        assert!(matches("type=Vehicle", "type=Vehicle&limit=10", Strictness::Partial));
        assert!(!matches("type=Vehicle", "type=Vehicle&limit=10", Strictness::Exact));
        assert!(!matches("type=Vehicle&limit=10", "type=Vehicle", Strictness::Partial));
    }

    #[test]
    fn an_unknown_parameter_is_kept_and_counted() {
        assert!(matches("vendor=x", "vendor=x", Strictness::Exact));
        assert!(!matches("type=Vehicle", "type=Vehicle&vendor=x", Strictness::Exact));
    }

    #[test]
    fn an_empty_query_string_has_no_parameter() {
        assert!(matches("", "", Strictness::Exact));
        assert!(matches("", "type=Vehicle", Strictness::Partial));
    }
}
