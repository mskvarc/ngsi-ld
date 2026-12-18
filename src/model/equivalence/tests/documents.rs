//! Entities and simplified entities: identifying members, types and scopes as sets, expiry, output-only members and
//! `@context` (clauses 4.5.1 and 4.5.4).

use crate::model::{
    Entity,
    Equivalent,
    Lossless,
    Output,
    Projected,
    SimplifiedEntity,
    equivalence::tests::{equivalent_answers, vehicle},
};

#[test]
fn types_and_scopes_compare_as_sets() {
    let entity = |types: &str, scopes: &str| format!(r#"{{"id": "urn:ngsi-ld:Vehicle:A4567", "type": {types}, "scope": {scopes}}}"#);
    assert!(equivalent_answers(
        &entity(r#""Vehicle""#, r#""/Madrid""#),
        &entity(r#"["Vehicle"]"#, r#"["/Madrid"]"#)
    ));
    assert!(equivalent_answers(
        &entity(r#"["Vehicle", "Car"]"#, r#"["/Madrid", "/Company/Fleet"]"#),
        &entity(r#"["Car", "Vehicle"]"#, r#"["/Company/Fleet", "/Madrid"]"#)
    ));
    assert!(!equivalent_answers(
        &entity(r#"["Vehicle", "Car"]"#, r#""/Madrid""#),
        &entity(r#""Vehicle""#, r#""/Madrid""#)
    ));
    assert!(!equivalent_answers(
        &entity(r#""Vehicle""#, r#""/Madrid""#),
        &entity(r#""Vehicle""#, r#""/Paris""#)
    ));
}

#[test]
fn the_identifier_context_and_attribute_names_compare_exactly() {
    let written = vehicle(r#""speed": {"type": "Property", "value": 80}"#);
    assert!(!equivalent_answers(
        &written,
        r#"{"id": "urn:ngsi-ld:Vehicle:B9211", "type": "Vehicle", "speed": {"type": "Property", "value": 80}}"#
    ));
    assert!(!equivalent_answers(&written, &vehicle(r#""velocity": {"type": "Property", "value": 80}"#)));
    assert!(!equivalent_answers(
        &written,
        &vehicle(r#""speed": {"type": "Property", "value": 80}, "@context": "https://example.org/context.jsonld""#)
    ));
    assert!(!equivalent_answers(
        &written,
        &vehicle(r#""speed": {"type": "Property", "value": 80}, "brand": {"type": "Property", "value": "Mercedes"}"#)
    ));
    assert!(equivalent_answers(
        &vehicle(r#""speed": {"type": "Property", "value": 80}, "brand": {"type": "Property", "value": "Mercedes"}"#),
        &vehicle(r#""brand": {"type": "Property", "value": "Mercedes"}, "speed": {"type": "Property", "value": 80.0}"#)
    ));
}

#[test]
fn the_expiry_and_the_system_timestamps_of_an_entity_compare_by_instant() {
    let stamped = |expires: &str, created: &str| vehicle(&format!(r#""expiresAt": "{expires}", "createdAt": "{created}""#));
    assert!(equivalent_answers(
        &stamped("2030-01-01T00:00:00.000Z", "2018-08-07T12:00:00.000000Z"),
        &stamped("2030-01-01T00:00:00Z", "2018-08-07T12:00:00Z")
    ));
    assert!(!equivalent_answers(
        &stamped("2030-01-01T00:00:00Z", "2018-08-07T12:00:00Z"),
        &stamped("2030-01-01T00:00:01Z", "2018-08-07T12:00:00Z")
    ));
    assert!(!equivalent_answers(
        &stamped("2030-01-01T00:00:00Z", "2018-08-07T12:00:00Z"),
        &stamped("2030-01-01T00:00:00Z", "2018-08-07T12:00:01Z")
    ));
}

#[test]
fn a_projected_entity_compares_the_identifying_members_it_holds() {
    let projected = |text: &str| Entity::<Output, Projected>::parse(text, Lossless::Normalized).unwrap();
    let speed = projected(r#"{"speed": {"type": "Property", "value": 80}}"#);
    assert!(speed.equivalent(&projected(r#"{"speed": {"type": "Property", "value": 80.0}}"#)));
    assert!(!speed.equivalent(&projected(r#"{"type": "Vehicle", "speed": {"type": "Property", "value": 80}}"#)));
    assert!(projected(r#"{"type": "Vehicle"}"#).equivalent(&projected(r#"{"type": ["Vehicle"]}"#)));
}

#[test]
fn simplified_entities_compare_their_values_up_to_spelling() {
    let simplified = |members: &str| SimplifiedEntity::parse(&vehicle(members)).unwrap();
    let written = simplified(
        r#""speed": 80, "category": {"vocab": "commercial"}, "street": {"languageMap": {"nl": "Grote Markt"}}, "fine": {"json": {"paid": 4.50, "currency": "EUR"}}, "location": {"type": "Point", "coordinates": [13.3986, 52.5547]}"#,
    );
    let answered = simplified(
        r#""fine": {"json": {"currency": "EUR", "paid": 4.5}}, "location": {"type": "Point", "coordinates": [13.39860, 52.5547]}, "street": {"languageMap": {"nl": ["Grote Markt"]}}, "category": {"vocab": ["commercial"]}, "speed": 80.0"#,
    );
    assert_ne!(written, answered);
    assert!(written.equivalent(&answered));
    assert!(!written.equivalent(&simplified(r#""speed": 81"#)));
}

#[test]
fn simplified_instances_are_paired_by_dataset_id() {
    let simplified = |members: &str| SimplifiedEntity::parse(&vehicle(members)).unwrap();
    let written = simplified(r#""speed": {"dataset": {"@none": 80, "urn:ngsi-ld:dataset:gps": 81.5}}"#);
    assert!(written.equivalent(&simplified(r#""speed": {"dataset": {"urn:ngsi-ld:dataset:gps": 81.50, "@none": 80.0}}"#)));
    assert!(!written.equivalent(&simplified(r#""speed": {"dataset": {"@none": 80, "urn:ngsi-ld:dataset:radar": 81.5}}"#)));
    assert!(!written.equivalent(&simplified(r#""speed": 80"#)));
}
