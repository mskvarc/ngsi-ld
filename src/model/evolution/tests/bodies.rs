//! The bodies a client sends that hold only the attributes of a temporal evolution, or the entity in simplified
//! temporal representation, as they are written; and the attributes of an evolution a broker answers.

use crate::model::{
    AttributeKind,
    Context,
    ContextError,
    DocumentError,
    DocumentErrorKind,
    EntityId,
    GeoValue,
    Input,
    LanguageMap,
    Lossless,
    MemberError,
    NameError,
    OneOrMany,
    Output,
    Property,
    RawJson,
    Scope,
    Value,
    VocabTerm,
    evolution::{DeletedInstance, Evolution, SimplifiedTemporalInput, TemporalAttributes, TemporalValue, TemporalValues, tests::time},
    geometry::{Geometry, Position, Shape},
};
use iri_rs::{IriRefBuf, iri};
use pretty_assertions::assert_eq;

/// An entity id from its text.
fn person(text: &str) -> EntityId {
    text.parse().unwrap()
}

/// The attributes of a temporal evolution a client sends: two instances of `speed`, then one of `brand`.
fn attributes() -> TemporalAttributes<Input> {
    let mut attributes = TemporalAttributes::<Input>::new();
    for (speed, at) in [(120, "2018-08-01T12:03:00Z"), (80, "2018-08-01T12:05:00Z")] {
        attributes
            .insert("speed".parse().unwrap(), Property::builder(speed).observed_at(time(at)).build().unwrap().into())
            .unwrap();
    }
    attributes
        .insert_identified(
            "brand".parse().unwrap(),
            "urn:ngsi-ld:Instance:1".parse().unwrap(),
            Property::builder("Mercedes").build().unwrap().into(),
        )
        .unwrap();
    attributes
}

#[test]
fn the_attributes_of_an_evolution_are_written_as_arrays_of_instances_in_both_forms() {
    insta::assert_snapshot!(
        attributes().render(Lossless::Normalized),
        @r#"{"speed":[{"type":"Property","value":120,"observedAt":"2018-08-01T12:03:00Z"},{"type":"Property","value":80,"observedAt":"2018-08-01T12:05:00Z"}],"brand":[{"type":"Property","value":"Mercedes","instanceId":"urn:ngsi-ld:Instance:1"}]}"#
    );
    insta::assert_snapshot!(
        attributes().render(Lossless::Concise),
        @r#"{"speed":[{"value":120,"observedAt":"2018-08-01T12:03:00Z"},{"value":80,"observedAt":"2018-08-01T12:05:00Z"}],"brand":[{"value":"Mercedes","instanceId":"urn:ngsi-ld:Instance:1"}]}"#
    );
}

#[test]
fn the_attributes_of_an_evolution_write_a_recorded_deletion() {
    let mut written = TemporalAttributes::<Input>::new();
    let deleted = DeletedInstance::builder(AttributeKind::Property, time("2018-08-01T12:07:00Z")).build();
    written.insert_deleted("speed".parse().unwrap(), deleted).unwrap();
    assert_eq!(
        written
            .get(&"speed".parse().unwrap())
            .map(|evolution| evolution.deleted_ats().flatten().count()),
        Some(1)
    );
    insta::assert_snapshot!(
        written.render(Lossless::Normalized),
        @r#"{"speed":[{"type":"Property","value":"urn:ngsi-ld:null","deletedAt":"2018-08-01T12:07:00Z"}]}"#
    );
}

#[test]
fn a_response_may_hold_an_attribute_with_no_instance() {
    let normalized = r#"{"speed":[{"type":"Property","value":120,"observedAt":"2018-08-01T12:03:00Z"}],"brand":[]}"#;
    let concise = r#"{"speed":[{"value":120,"observedAt":"2018-08-01T12:03:00Z"}],"brand":[]}"#;
    for (text, form) in [(normalized, Lossless::Normalized), (concise, Lossless::Concise)] {
        let read = TemporalAttributes::<Output>::parse(text, form).unwrap();
        assert_eq!(read.get(&"brand".parse().unwrap()).map(Evolution::len), Some(0), "{text}");
        assert_eq!(read.render(form).to_string(), text);
    }
}

#[test]
fn the_attributes_a_broker_answers_keep_their_output_only_members() {
    let text = r#"{"speed":[{"type":"Property","value":120,"observedAt":"2018-08-01T12:03:00Z","createdAt":"2018-08-01T12:03:01Z","instanceId":"urn:ngsi-ld:Instance:1"}]}"#;
    let read = TemporalAttributes::<Output>::parse(text, Lossless::Normalized).unwrap();
    assert_eq!(read.render(Lossless::Normalized).to_string(), text);
}

#[test]
fn the_attributes_of_an_evolution_are_not_in_the_simplified_representation() {
    let simplified = r#"{"pairs":{"type":"JsonProperty","jsons":[[{"json":[{"code":"p"}]},"2022-08-09T18:25:02Z"]]}}"#;
    for form in [Lossless::Normalized, Lossless::Concise] {
        assert!(TemporalAttributes::<Output>::parse(simplified, form).is_err(), "{form:?}");
    }
}

/// The error of reading `text` as the attributes of an evolution a broker answers, in normalized form.
fn refused_attributes(text: &str) -> DocumentError {
    TemporalAttributes::<Output>::parse(text, Lossless::Normalized).unwrap_err()
}

#[test]
fn the_attributes_of_an_evolution_refuse_an_attribute_given_twice() {
    let error = refused_attributes(r#"{"speed":[{"type":"Property","value":1}],"speed":[{"type":"Property","value":2}]}"#);
    assert!(error.path.is_empty());
    assert!(matches!(error.kind, DocumentErrorKind::Member(MemberError::DuplicateMember { member }) if member == "speed"));
}

#[test]
fn the_attributes_of_an_evolution_refuse_a_member_that_is_no_attribute_name() {
    let error = refused_attributes(r#"{"1speed":[{"type":"Property","value":1}]}"#);
    assert_eq!(error.path.to_string(), "1speed");
    assert!(matches!(
        error.kind,
        DocumentErrorKind::Member(MemberError::Name {
            source: NameError::InvalidStart { found: '1', position: 0 }
        })
    ));
}

#[test]
fn the_attributes_of_an_evolution_check_their_context_and_do_not_keep_it() {
    let read = TemporalAttributes::<Output>::parse(
        r#"{"@context":"https://example.org/context.jsonld","speed":[{"type":"Property","value":120}]}"#,
        Lossless::Normalized,
    )
    .unwrap();
    assert_eq!(read.render(Lossless::Normalized).to_string(), r#"{"speed":[{"type":"Property","value":120}]}"#);
    let invalid = refused_attributes(r#"{"@context":3,"speed":[{"type":"Property","value":120}]}"#);
    assert!(invalid.path.is_empty());
    assert!(matches!(
        invalid.kind,
        DocumentErrorKind::Member(MemberError::Context {
            source: ContextError::NotAnEntry
        })
    ));
    let twice = refused_attributes(r#"{"@context":"https://example.org/a.jsonld","@context":"https://example.org/b.jsonld"}"#);
    assert!(twice.path.is_empty());
    assert!(matches!(twice.kind, DocumentErrorKind::Member(MemberError::DuplicateMember { member }) if member == "@context"));
}

#[test]
fn the_attributes_of_an_evolution_are_an_object() {
    for text in ["[]", r#""speed""#, "null"] {
        let error = refused_attributes(text);
        assert!(error.path.is_empty(), "{text}");
        assert!(matches!(error.kind, DocumentErrorKind::Member(MemberError::NotAnObject)), "{text}");
    }
}

#[test]
fn a_simplified_temporal_input_writes_its_scope_its_attributes_and_its_context_last() {
    let vehicle = || {
        SimplifiedTemporalInput::builder()
            .id(iri!("urn:ngsi-ld:Vehicle:B9211"))
            .entity_type("Vehicle")
            .scope(TemporalValue {
                value: OneOrMany::from("/Madrid".parse::<Scope>().unwrap()),
                time: time("2018-08-01T12:00:00Z"),
            })
            .values(
                "speed",
                TemporalValues::Property(vec![
                    TemporalValue {
                        value: Value::from(120),
                        time: time("2018-08-01T12:03:00Z"),
                    },
                    TemporalValue {
                        value: Value::from(80),
                        time: time("2018-08-01T12:05:00Z"),
                    },
                ]),
            )
    };
    insta::assert_snapshot!(
        vehicle().build().unwrap().render(),
        @r#"{"id":"urn:ngsi-ld:Vehicle:B9211","type":"Vehicle","scope":{"type":"Property","values":[["/Madrid","2018-08-01T12:00:00Z"]]},"speed":{"type":"Property","values":[[120,"2018-08-01T12:03:00Z"],[80,"2018-08-01T12:05:00Z"]]}}"#
    );
    let context = Context::from(IriRefBuf::new("https://example.org/context.jsonld").unwrap());
    insta::assert_snapshot!(
        vehicle().context(context).build().unwrap().render(),
        @r#"{"id":"urn:ngsi-ld:Vehicle:B9211","type":"Vehicle","scope":{"type":"Property","values":[["/Madrid","2018-08-01T12:00:00Z"]]},"speed":{"type":"Property","values":[[120,"2018-08-01T12:03:00Z"],[80,"2018-08-01T12:05:00Z"]]},"@context":"https://example.org/context.jsonld"}"#
    );
}

#[test]
fn a_simplified_temporal_input_writes_each_of_the_eight_families_of_clause_4_5_9() {
    let first = "2022-08-09T18:25:02Z";
    let vehicle = SimplifiedTemporalInput::builder()
        .id(iri!("urn:ngsi-ld:Vehicle:B9211"))
        .entity_type("Vehicle")
        .values(
            "name",
            TemporalValues::Property(vec![
                TemporalValue {
                    value: Value::from("Joe Bloggs"),
                    time: time(first),
                },
                TemporalValue {
                    value: Value::from("Bill Smith"),
                    time: time("2022-08-10T18:25:02Z"),
                },
            ]),
        )
        .values(
            "location",
            TemporalValues::GeoProperty(vec![TemporalValue {
                value: GeoValue::from(Geometry::from(Shape::Point(Position::try_new(13.5, 52.5).unwrap()))),
                time: time(first),
            }]),
        )
        .values(
            "says",
            TemporalValues::LanguageProperty(vec![TemporalValue {
                value: LanguageMap::try_from_pairs([("en", "yes"), ("fr", "oui")]).unwrap(),
                time: time(first),
            }]),
        )
        .values(
            "period",
            TemporalValues::ListProperty(vec![TemporalValue {
                value: vec![Value::from("First"), Value::from("Second")],
                time: time(first),
            }]),
        )
        .values(
            "parkingTickets",
            TemporalValues::JsonProperty(vec![TemporalValue {
                value: r#"[{"id":"a","value":"b"}]"#.parse::<RawJson>().unwrap(),
                time: time(first),
            }]),
        )
        .values(
            "gender",
            TemporalValues::VocabProperty(vec![TemporalValue {
                value: OneOrMany::from("Male".parse::<VocabTerm>().unwrap()),
                time: time(first),
            }]),
        )
        .values(
            "spouse",
            TemporalValues::Relationship(vec![
                TemporalValue {
                    value: OneOrMany::from(person("urn:ngsi-ld:Person:1")),
                    time: time(first),
                },
                TemporalValue {
                    value: OneOrMany::try_from(vec![person("urn:ngsi-ld:Person:1"), person("urn:ngsi-ld:Person:2")]).unwrap(),
                    time: time("2022-08-10T18:25:02Z"),
                },
            ]),
        )
        .values(
            "membersPresent",
            TemporalValues::ListRelationship(vec![TemporalValue {
                value: vec![person("urn:ngsi-ld:Person:1"), person("urn:ngsi-ld:Person:2")],
                time: time(first),
            }]),
        )
        .build()
        .unwrap();
    insta::assert_snapshot!(
        vehicle.render(),
        @r#"{"id":"urn:ngsi-ld:Vehicle:B9211","type":"Vehicle","name":{"type":"Property","values":[["Joe Bloggs","2022-08-09T18:25:02Z"],["Bill Smith","2022-08-10T18:25:02Z"]]},"location":{"type":"GeoProperty","values":[[{"type":"Point","coordinates":[13.5,52.5]},"2022-08-09T18:25:02Z"]]},"says":{"type":"LanguageProperty","languageMaps":[[{"languageMap":{"en":"yes","fr":"oui"}},"2022-08-09T18:25:02Z"]]},"period":{"type":"ListProperty","valueLists":[[["First","Second"],"2022-08-09T18:25:02Z"]]},"parkingTickets":{"type":"JsonProperty","jsons":[[{"json":[{"id":"a","value":"b"}]},"2022-08-09T18:25:02Z"]]},"gender":{"type":"VocabProperty","vocabs":[[{"vocab":"Male"},"2022-08-09T18:25:02Z"]]},"spouse":{"type":"Relationship","objects":[["urn:ngsi-ld:Person:1","2022-08-09T18:25:02Z"],[["urn:ngsi-ld:Person:1","urn:ngsi-ld:Person:2"],"2022-08-10T18:25:02Z"]]},"membersPresent":{"type":"ListRelationship","objectLists":[[["urn:ngsi-ld:Person:1","urn:ngsi-ld:Person:2"],"2022-08-09T18:25:02Z"]]}}"#
    );
}
