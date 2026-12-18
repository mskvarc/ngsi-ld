//! The spellings of Tables 6.3.7-1 and 6.3.12-1 a request writes.

use crate::{
    http::{
        operation::{
            ArgumentError,
            RepresentationSpelling,
            RepresentationToken,
            SystemAttributes,
            TemporalRepresentation,
            representation_spelling::RepresentationFamily,
        },
        query_string::QueryString,
    },
    model::Representation,
};
use pretty_assertions::assert_eq;

/// The query string a request writes for `representation` in `spelling`, with or without `sysAttrs`.
fn written<R: RepresentationFamily>(representation: R, spelling: RepresentationSpelling, system_attributes: SystemAttributes) -> String {
    let mut query = QueryString::default();
    spelling.push_format(&mut query, representation);
    spelling.push_options(&mut query, representation, system_attributes);
    query.to_string()
}

#[test]
fn the_default_spelling_writes_format_and_leaves_normalized_out() {
    let spelling = RepresentationSpelling::default();
    assert_eq!(written(Representation::Normalized, spelling, SystemAttributes::Exclude), "");
    assert_eq!(written(Representation::Concise, spelling, SystemAttributes::Exclude), "format=concise");
    assert_eq!(
        written(Representation::Simplified, spelling, SystemAttributes::Include),
        "format=simplified&options=sysAttrs"
    );
    assert_eq!(
        written(TemporalRepresentation::Simplified, spelling, SystemAttributes::Exclude),
        "format=temporalValues"
    );
    assert_eq!(
        written(TemporalRepresentation::Aggregated, spelling, SystemAttributes::Include),
        "format=aggregatedValues&options=sysAttrs"
    );
}

#[test]
fn every_spelling_of_tables_6_3_7_1_and_6_3_12_1_is_written() {
    let base = RepresentationSpelling::default();
    let omit = SystemAttributes::Exclude;
    assert_eq!(written(Representation::Normalized, base.explicit_normalized(), omit), "format=normalized");
    assert_eq!(written(TemporalRepresentation::Normalized, base.explicit_normalized(), omit), "");
    assert_eq!(written(Representation::Simplified, base.key_values(), omit), "format=keyValues");
    assert_eq!(written(Representation::Concise, base.key_values(), omit), "format=concise");
    let options = base.in_options();
    assert_eq!(written(Representation::Normalized, options, SystemAttributes::Include), "options=sysAttrs");
    assert_eq!(written(Representation::Concise, options, omit), "options=concise");
    assert_eq!(
        written(Representation::Simplified, options.key_values(), SystemAttributes::Include),
        "options=keyValues,sysAttrs"
    );
    assert_eq!(written(Representation::Normalized, options.explicit_normalized(), omit), "options=normalized");
    assert_eq!(
        written(TemporalRepresentation::Simplified, options, SystemAttributes::Include),
        "options=temporalValues,sysAttrs"
    );
    assert_eq!(written(TemporalRepresentation::Aggregated, options, omit), "options=aggregatedValues");
}

#[test]
fn a_keyword_beside_the_format_is_written_after_it_and_needs_a_format() {
    let aggregated = RepresentationSpelling::default().format_over_options(RepresentationToken::AggregatedValues);
    assert_eq!(
        written(TemporalRepresentation::Simplified, aggregated, SystemAttributes::Exclude),
        "format=temporalValues&options=aggregatedValues"
    );
    assert!(matches!(
        aggregated.check(TemporalRepresentation::Normalized),
        Err(ArgumentError::OptionsKeywordWithoutFormat {
            keyword: RepresentationToken::AggregatedValues
        })
    ));
    assert!(aggregated.check(TemporalRepresentation::Simplified).is_ok());
    assert_eq!(
        written(Representation::Normalized, aggregated, SystemAttributes::Include),
        "format=normalized&options=aggregatedValues,sysAttrs"
    );
    let values = RepresentationSpelling::default().format_over_options(RepresentationToken::TemporalValues);
    assert_eq!(
        written(TemporalRepresentation::Aggregated, values, SystemAttributes::Exclude),
        "format=aggregatedValues&options=temporalValues"
    );
    let key_values = RepresentationSpelling::default().format_over_options(RepresentationToken::KeyValues);
    assert_eq!(
        written(Representation::Concise, key_values, SystemAttributes::Exclude),
        "format=concise&options=keyValues"
    );
}

#[test]
fn the_tokens_are_spelled_as_the_tables_write_them() {
    assert_eq!("temporalValues".parse(), Ok(RepresentationToken::TemporalValues));
    assert_eq!(TemporalRepresentation::Aggregated.table_token(), Some(RepresentationToken::AggregatedValues));
    assert_eq!(TemporalRepresentation::Normalized.table_token(), None);
    assert_eq!(Representation::Simplified.table_token(), Some(RepresentationToken::Simplified));
}
