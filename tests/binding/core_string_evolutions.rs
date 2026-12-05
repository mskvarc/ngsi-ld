//! Core strings written as JSON-LD value objects in the temporal evolution of an entity, in normalized and concise
//! (clauses 4.5.7 and 4.5.8), simplified (clause 4.5.9) and aggregated (clause 4.5.19) representation.
//!
//! The `@list` members of the simplified and aggregated representations (`values`, `objects`, `avg`, ...) have no type
//! mapping in the Core `@context`, so JSON-LD compaction under a default language or base direction writes each string
//! they hold, the time of a pair and the start and end of a period among them, as a value object (clause 5.5.7,
//! JSON-LD 1.1 API section 6.3.2). Each reads as the bare string does and is written back bare.

use crate::core_strings::{NULL, POINT, reads_as_bare, vehicle};
use ngsi_ld::model::{
    DocumentError,
    Lossless,
    Output,
    evolution::{AggregatedTemporalEntity, SimplifiedTemporalEntity, TemporalEntity, TemporalValues},
};

/// The time of the data points.
const TIME: &str = r#""2024-05-01T10:00:00Z""#;

/// Reads a temporal evolution in `form`.
fn evolution(form: Lossless) -> impl Fn(&str) -> Result<TemporalEntity<Output>, DocumentError> {
    move |text| TemporalEntity::<Output>::parse(text, form)
}

/// Writes a temporal evolution in `form`.
fn evolution_text(form: Lossless) -> impl Fn(&TemporalEntity<Output>) -> String {
    move |entity| entity.render(form).to_string()
}

/// Reads an entity in simplified temporal representation and writes it back.
fn simplified_reads_as_bare(member: &str, text: &str) -> SimplifiedTemporalEntity {
    reads_as_bare(&vehicle(member), text, SimplifiedTemporalEntity::parse, |entity| entity.render().to_string())
}

#[test]
fn unit_code_of_a_temporal_instance_reads_as_the_unit_in_each_kind_and_form() {
    for (form, member) in [
        (
            Lossless::Normalized,
            r#""t":[{"type":"Property","value":21,"observedAt":"2024-05-01T10:00:00Z","unitCode":%}]"#,
        ),
        (
            Lossless::Normalized,
            r#""t":[{"type":"GeoProperty","value":{"type":"Point","coordinates":[1,2]},"observedAt":"2024-05-01T10:00:00Z","unitCode":%}]"#,
        ),
        (
            Lossless::Normalized,
            r#""t":[{"type":"ListProperty","valueList":[21,22],"observedAt":"2024-05-01T10:00:00Z","unitCode":%}]"#,
        ),
        (Lossless::Concise, r#""t":[{"value":21,"observedAt":"2024-05-01T10:00:00Z","unitCode":%}]"#),
        (
            Lossless::Concise,
            r#""t":[{"value":{"type":"Point","coordinates":[1,2]},"observedAt":"2024-05-01T10:00:00Z","unitCode":%}]"#,
        ),
        (
            Lossless::Concise,
            r#""t":[{"valueList":[21,22],"observedAt":"2024-05-01T10:00:00Z","unitCode":%}]"#,
        ),
    ] {
        let read = reads_as_bare(&vehicle(member), r#""CEL""#, evolution(form), evolution_text(form));
        assert!(evolution_text(form)(&read).contains(r#""unitCode":"CEL""#), "{member}");
    }
}

/// Clause 4.5.6 records a removed scope as an instance holding the NGSI-LD Null.
#[test]
fn a_removed_scope_in_a_temporal_evolution_is_the_null_in_either_spelling() {
    let read = reads_as_bare(
        &vehicle(r#""scope":[{"type":"Property","value":%,"deletedAt":"2024-05-01T10:00:00Z"}]"#),
        NULL,
        evolution(Lossless::Normalized),
        evolution_text(Lossless::Normalized),
    );
    assert!(read.scope.first().is_some_and(|instance| instance.value().is_removed()));
}

/// Clause 4.5.9 pairs each payload with its time in a `@list` member of each kind, and Annex C.5.16 the scopes in
/// `values`.
#[test]
fn the_time_of_each_simplified_temporal_pair_reads_in_either_spelling() {
    for member in [
        r#""speed":{"type":"Property","values":[[80,%]]}"#,
        r#""location":{"type":"GeoProperty","values":[[{"type":"Point","coordinates":[1,2]},%]]}"#,
        r#""name":{"type":"LanguageProperty","languageMaps":[[{"languageMap":{"fr":"Grand Place"}},%]]}"#,
        r#""category":{"type":"VocabProperty","vocabs":[[{"vocab":"Car"},%]]}"#,
        r#""readings":{"type":"ListProperty","valueLists":[[[1,2],%]]}"#,
        r#""config":{"type":"JsonProperty","jsons":[[{"json":{"a":1}},%]]}"#,
        r#""owner":{"type":"Relationship","objects":[["urn:ngsi-ld:Person:Bob",%]]}"#,
        r#""route":{"type":"ListRelationship","objectLists":[[["urn:ngsi-ld:City:Antwerp"],%]]}"#,
        r#""scope":{"type":"Property","values":[["/Madrid",%]]}"#,
    ] {
        let read = simplified_reads_as_bare(member, TIME);
        let points = read.attributes.values().next().map_or(read.scope.len(), TemporalValues::len);
        assert_eq!(points, 1, "{member}");
    }
}

/// Clause 4.5.9 writes the objects of a Relationship and a `ListRelationship` as entity ids in the `@list` members
/// `objects` and `objectLists`; clause 4.7.2 lets the geometry in `values` be a string.
#[test]
fn the_payload_strings_of_simplified_temporal_pairs_read_in_either_spelling() {
    for (member, text) in [
        (
            r#""owner":{"type":"Relationship","objects":[[%,"2024-05-01T10:00:00Z"]]}"#,
            r#""urn:ngsi-ld:Person:Bob""#,
        ),
        (
            r#""owner":{"type":"Relationship","objects":[[[%,"urn:ngsi-ld:Person:Alice"],"2024-05-01T10:00:00Z"]]}"#,
            r#""urn:ngsi-ld:Person:Bob""#,
        ),
        (
            r#""route":{"type":"ListRelationship","objectLists":[[[%,"urn:ngsi-ld:City:Ghent"],"2024-05-01T10:00:00Z"]]}"#,
            r#""urn:ngsi-ld:City:Antwerp""#,
        ),
        (r#""location":{"type":"GeoProperty","values":[[%,"2024-05-01T10:00:00Z"]]}"#, POINT),
        (r#""scope":{"type":"Property","values":[[%,"2024-05-01T10:00:00Z"]]}"#, r#""/Madrid""#),
    ] {
        simplified_reads_as_bare(member, text);
    }
}

/// Clause 4.5.19 gives each period as `[value, start, end]` in the `@list` member of its aggregation method.
#[test]
fn the_start_and_end_of_an_aggregated_period_read_in_either_spelling() {
    for (member, text) in [
        (r#""speed":{"type":"Property","avg":[[80,%,"2024-05-01T11:00:00Z"]]}"#, TIME),
        (
            r#""speed":{"type":"Property","max":[[120,"2024-05-01T10:00:00Z",%]]}"#,
            r#""2024-05-01T11:00:00Z""#,
        ),
        (r#""owner":{"type":"Relationship","distinctCount":[[2,%,"2024-05-01T11:00:00Z"]]}"#, TIME),
    ] {
        let read = reads_as_bare(&vehicle(member), text, AggregatedTemporalEntity::parse, |entity| entity.render().to_string());
        assert_eq!(read.attributes.len(), 1, "{member}");
    }
}
