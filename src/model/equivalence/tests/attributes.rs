//! Attributes of every kind, their shared and output-only members, sub-attributes and instances (clauses 4.5.2 to
//! 4.5.5, 4.5.18 to 4.5.24).

use crate::model::{
    Entity,
    Equivalent,
    equivalence::tests::{answer, equivalent_answers, vehicle},
};
use pretty_assertions::{assert_eq, assert_ne};

#[test]
fn a_property_compares_its_value_timestamps_unit_code_and_value_type() {
    let speed = |member: &str| vehicle(&format!(r#""speed": {{"type": "Property", {member}}}"#));
    let written = speed(r#""value": 80, "unitCode": "KMH", "valueType": "xsd:integer", "observedAt": "2018-08-07T12:00:00.000Z""#);
    assert!(equivalent_answers(
        &written,
        &speed(r#""value": 80.0, "unitCode": "KMH", "valueType": "xsd:integer", "observedAt": "2018-08-07T12:00:00Z""#)
    ));
    for different in [
        r#""value": 81, "unitCode": "KMH", "valueType": "xsd:integer", "observedAt": "2018-08-07T12:00:00Z""#,
        r#""value": 80, "unitCode": "MTS", "valueType": "xsd:integer", "observedAt": "2018-08-07T12:00:00Z""#,
        r#""value": 80, "unitCode": "KMH", "valueType": "xsd:decimal", "observedAt": "2018-08-07T12:00:00Z""#,
        r#""value": 80, "unitCode": "KMH", "valueType": "xsd:integer", "observedAt": "2018-08-07T12:00:01Z""#,
        r#""value": 80, "unitCode": "KMH", "valueType": "xsd:integer""#,
    ] {
        assert!(!equivalent_answers(&written, &speed(different)), "{different}");
    }
}

#[test]
fn a_property_value_holding_a_typed_timestamp_compares_its_instant() {
    let checked = |at: &str| {
        vehicle(&format!(
            r#""lastService": {{"type": "Property", "value": {{"@type": "DateTime", "@value": "{at}"}}}}"#
        ))
    };
    assert!(equivalent_answers(&checked("2018-08-07T12:00:00.000Z"), &checked("2018-08-07T12:00:00Z")));
    assert!(!equivalent_answers(&checked("2018-08-07T12:00:00Z"), &checked("2018-08-07T13:00:00Z")));
}

#[test]
fn a_geo_property_compares_its_coordinates_as_numbers() {
    let location = |coordinates: &str| {
        vehicle(&format!(
            r#""location": {{"type": "GeoProperty", "value": {{"type": "Point", "coordinates": {coordinates}}}}}"#
        ))
    };
    assert!(equivalent_answers(&location("[13.3986, 52.5547]"), &location("[13.39860, 52.5547]")));
    assert!(!equivalent_answers(&location("[13.3986, 52.5547]"), &location("[52.5547, 13.3986]")));
}

#[test]
fn a_language_property_compares_each_language_as_a_set_of_texts() {
    let street = |map: &str| vehicle(&format!(r#""street": {{"type": "LanguageProperty", "languageMap": {map}}}"#));
    let written = street(r#"{"fr": ["Grand Place", "Grand-Place"], "nl": "Grote Markt"}"#);
    assert!(equivalent_answers(
        &written,
        &street(r#"{"nl": ["Grote Markt"], "fr": ["Grand-Place", "Grand Place"]}"#)
    ));
    assert!(!equivalent_answers(&written, &street(r#"{"fr": "Grand Place", "nl": "Grote Markt"}"#)));
    assert!(!equivalent_answers(&written, &street(r#"{"fr": ["Grand Place", "Grand-Place"]}"#)));
}

#[test]
fn a_vocab_property_compares_its_terms_as_a_set() {
    let category = |vocab: &str| vehicle(&format!(r#""category": {{"type": "VocabProperty", "vocab": {vocab}}}"#));
    assert!(equivalent_answers(&category(r#""commercial""#), &category(r#"["commercial"]"#)));
    assert!(equivalent_answers(
        &category(r#"["commercial", "municipal"]"#),
        &category(r#"["municipal", "commercial"]"#)
    ));
    assert!(!equivalent_answers(&category(r#"["commercial", "municipal"]"#), &category(r#""commercial""#)));
}

#[test]
fn a_list_property_compares_its_values_in_order() {
    let readings = |list: &str| vehicle(&format!(r#""readings": {{"type": "ListProperty", "valueList": {list}}}"#));
    assert!(equivalent_answers(&readings("[1.50, 2, 3]"), &readings("[1.5, 2.0, 3]")));
    assert!(!equivalent_answers(&readings("[1, 2, 3]"), &readings("[3, 2, 1]")));
}

#[test]
fn a_json_property_compares_its_json_members_by_name() {
    let fine = |json: &str| vehicle(&format!(r#""fine": {{"type": "JsonProperty", "json": {json}}}"#));
    assert!(equivalent_answers(
        &fine(r#"{"paid": 4.50, "currency": "EUR"}"#),
        &fine(r#"{"currency": "EUR", "paid": 4.5}"#)
    ));
    assert!(!equivalent_answers(&fine(r#"{"paid": 4.50}"#), &fine(r#"{"paid": 4.05}"#)));
}

#[test]
fn a_relationship_compares_its_objects_and_object_types_as_sets() {
    let owned = |members: &str| vehicle(&format!(r#""ownedBy": {{"type": "Relationship", {members}}}"#));
    assert!(equivalent_answers(
        &owned(r#""object": "urn:ngsi-ld:Person:Alice""#),
        &owned(r#""object": ["urn:ngsi-ld:Person:Alice"]"#)
    ));
    assert!(equivalent_answers(
        &owned(r#""object": ["urn:ngsi-ld:Person:Alice", "urn:ngsi-ld:Person:Bob"], "objectType": ["Person", "Driver"]"#),
        &owned(r#""object": ["urn:ngsi-ld:Person:Bob", "urn:ngsi-ld:Person:Alice"], "objectType": ["Driver", "Person"]"#)
    ));
    assert!(!equivalent_answers(
        &owned(r#""object": "urn:ngsi-ld:Person:Alice""#),
        &owned(r#""object": "urn:ngsi-ld:Person:Bob""#)
    ));
    assert!(!equivalent_answers(
        &owned(r#""object": "urn:ngsi-ld:Person:Alice", "objectType": "Person""#),
        &owned(r#""object": "urn:ngsi-ld:Person:Alice""#)
    ));
}

#[test]
fn fifty_thousand_objects_compare_as_a_set_in_time_proportional_to_their_number() {
    let objects = |numbers: &mut dyn Iterator<Item = usize>| {
        let ids: Vec<String> = numbers.map(|number| format!(r#""urn:ngsi-ld:Person:{number}""#)).collect();
        vehicle(&format!(r#""knows": {{"type": "Relationship", "object": [{}]}}"#, ids.join(", ")))
    };
    assert!(equivalent_answers(&objects(&mut (0..50_000)), &objects(&mut (0..50_000).rev())));
    assert!(!equivalent_answers(&objects(&mut (0..50_000)), &objects(&mut (1..=50_000))));
}

#[test]
fn fifty_thousand_texts_of_one_language_compare_as_a_set() {
    let names = |numbers: &mut dyn Iterator<Item = usize>| {
        let texts: Vec<String> = numbers.map(|number| format!(r#""name {number}""#)).collect();
        vehicle(&format!(
            r#""alias": {{"type": "LanguageProperty", "languageMap": {{"en": [{}]}}}}"#,
            texts.join(", ")
        ))
    };
    assert!(equivalent_answers(&names(&mut (0..50_000)), &names(&mut (0..50_000).rev())));
    assert!(!equivalent_answers(&names(&mut (0..50_000)), &names(&mut (1..=50_000))));
}

#[test]
fn a_list_relationship_compares_its_objects_in_order() {
    let route = |members: &str| vehicle(&format!(r#""route": {{"type": "ListRelationship", {members}}}"#));
    let written = route(r#""objectList": ["urn:ngsi-ld:Stop:1", "urn:ngsi-ld:Stop:2"], "objectType": "Stop""#);
    assert!(equivalent_answers(
        &written,
        &route(r#""objectList": ["urn:ngsi-ld:Stop:1", "urn:ngsi-ld:Stop:2"], "objectType": ["Stop"]"#)
    ));
    assert!(!equivalent_answers(
        &written,
        &route(r#""objectList": ["urn:ngsi-ld:Stop:2", "urn:ngsi-ld:Stop:1"], "objectType": "Stop""#)
    ));
}

#[test]
fn attributes_of_different_kinds_are_not_equivalent() {
    let property = vehicle(r#""owner": {"type": "Property", "value": "urn:ngsi-ld:Person:Alice"}"#);
    let relationship = vehicle(r#""owner": {"type": "Relationship", "object": "urn:ngsi-ld:Person:Alice"}"#);
    assert!(!equivalent_answers(&property, &relationship));
}

#[test]
fn sub_attributes_are_compared_at_every_level() {
    let speed = |accuracy: &str, at: &str| {
        vehicle(&format!(
            r#""speed": {{"type": "Property", "value": 80, "accuracy": {{"type": "Property", "value": {accuracy}, "measuredBy": {{"type": "Relationship", "object": "urn:ngsi-ld:Device:1", "observedAt": "{at}"}}}}}}"#
        ))
    };
    assert!(equivalent_answers(
        &speed("0.5", "2018-08-07T12:00:00.000Z"),
        &speed("0.50", "2018-08-07T12:00:00Z")
    ));
    assert!(!equivalent_answers(
        &speed("0.5", "2018-08-07T12:00:00Z"),
        &speed("0.6", "2018-08-07T12:00:00Z")
    ));
    assert!(!equivalent_answers(
        &speed("0.5", "2018-08-07T12:00:00Z"),
        &speed("0.5", "2018-08-07T12:00:01Z")
    ));
}

#[test]
fn instances_are_paired_by_dataset_id_whatever_their_order() {
    let gps = r#"{"type": "Property", "value": 81, "datasetId": "urn:ngsi-ld:dataset:gps"}"#;
    let wheel = r#"{"type": "Property", "value": 80, "datasetId": "urn:ngsi-ld:dataset:wheel"}"#;
    let reading = r#"{"type": "Property", "value": 79}"#;
    let speed = |instances: &[&str]| vehicle(&format!(r#""speed": [{}]"#, instances.join(", ")));
    let written = answer(&speed(&[gps, wheel, reading]));
    let reordered = answer(&speed(&[reading, wheel, gps]));
    assert_eq!(written, reordered);
    assert!(written.equivalent(&reordered));
    let other_gps = r#"{"type": "Property", "value": 81, "datasetId": "urn:ngsi-ld:dataset:radar"}"#;
    assert!(!equivalent_answers(&speed(&[gps, wheel, reading]), &speed(&[other_gps, wheel, reading])));
    assert!(!equivalent_answers(&speed(&[gps, wheel, reading]), &speed(&[gps, wheel])));
}

#[test]
fn the_default_instance_written_with_none_is_equivalent_to_one_written_without_a_dataset_id() {
    let explicit = vehicle(
        r#""speed": [{"type": "Property", "value": 80, "datasetId": "@none"}, {"type": "Property", "value": 81, "datasetId": "urn:ngsi-ld:dataset:gps"}]"#,
    );
    let implicit = vehicle(r#""speed": [{"type": "Property", "value": 81, "datasetId": "urn:ngsi-ld:dataset:gps"}, {"type": "Property", "value": 80}]"#);
    assert_ne!(answer(&explicit), answer(&implicit));
    assert!(equivalent_answers(&explicit, &implicit));
}

#[test]
fn output_only_members_are_compared_up_to_spelling() {
    let speed = |members: &str| vehicle(&format!(r#""speed": {{"type": "Property", "value": 80, {members}}}"#));
    assert!(equivalent_answers(
        &speed(r#""createdAt": "2018-08-07T12:00:00.000Z", "previousValue": 75, "instanceId": "urn:ngsi-ld:instance:1""#),
        &speed(r#""createdAt": "2018-08-07T12:00:00Z", "previousValue": 75.0, "instanceId": "urn:ngsi-ld:instance:1""#)
    ));
    assert!(!equivalent_answers(
        &speed(r#""createdAt": "2018-08-07T12:00:00Z", "instanceId": "urn:ngsi-ld:instance:1""#),
        &speed(r#""createdAt": "2018-08-07T12:00:00Z", "instanceId": "urn:ngsi-ld:instance:2""#)
    ));
    assert!(!equivalent_answers(&speed(r#""previousValue": 75"#), &speed(r#""previousValue": 76"#)));
}

#[test]
fn linked_entities_are_compared_up_to_spelling() {
    let parked = |members: &str| {
        vehicle(&format!(
            r#""isParked": {{"type": "Relationship", "object": "urn:ngsi-ld:OffStreetParking:Downtown1", "entity": {{"id": "urn:ngsi-ld:OffStreetParking:Downtown1", "type": "OffStreetParking", "availableSpotNumber": {{"type": "Property", {members}}}}}}}"#
        ))
    };
    assert!(equivalent_answers(
        &parked(r#""value": 121, "observedAt": "2017-07-29T12:05:02.000Z""#),
        &parked(r#""value": 121.0, "observedAt": "2017-07-29T12:05:02Z""#)
    ));
    assert!(!equivalent_answers(&parked(r#""value": 121"#), &parked(r#""value": 122"#)));
}

#[test]
fn the_linked_entities_of_several_objects_compare_whatever_their_order() {
    let linked = |number: u8, spots: &str| {
        format!(r#"{{"id": "urn:ngsi-ld:OffStreetParking:{number}", "type": "OffStreetParking", "spots": {{"type": "Property", "value": {spots}}}}}"#)
    };
    let parked = |entities: [String; 2]| {
        vehicle(&format!(
            r#""isParked": {{"type": "Relationship", "object": ["urn:ngsi-ld:OffStreetParking:1", "urn:ngsi-ld:OffStreetParking:2"], "entity": [{}]}}"#,
            entities.join(", ")
        ))
    };
    let written = parked([linked(1, "10"), linked(2, "20")]);
    assert!(equivalent_answers(&written, &parked([linked(2, "20.0"), linked(1, "10")])));
    assert!(!equivalent_answers(&written, &parked([linked(2, "20"), linked(1, "11")])));
}

#[test]
fn a_digital_signature_is_compared_up_to_spelling() {
    let address = |sealed: &str, revision: &str| {
        vehicle(&format!(
            r#""address": {{"type": "Property", "value": {{"postalCode": "1000"}}, "ngsildproof": {{"type": "Property", "entityIdSealed": "urn:ngsi-ld:Vehicle:A4567", "entityTypeSealed": {sealed}, "value": {{"type": "DataIntegrityProof", "revision": {revision}}}}}}}"#
        ))
    };
    assert!(equivalent_answers(&address(r#""Vehicle""#, "2"), &address(r#"["Vehicle"]"#, "2.0")));
    assert!(!equivalent_answers(&address(r#""Vehicle""#, "2"), &address(r#""Vehicle""#, "3")));
}

#[test]
fn a_request_entity_is_equivalent_to_an_answer_once_the_output_only_members_are_dropped() {
    let written: Entity<_> = answer(&vehicle(
        r#""speed": {"type": "Property", "value": 80, "observedAt": "2018-08-07T12:00:00.000Z"}"#,
    ))
    .into_input()
    .unwrap();
    let answered = answer(&vehicle(
        r#""speed": {"type": "Property", "value": 80.0, "observedAt": "2018-08-07T12:00:00Z", "createdAt": "2018-08-07T12:00:01Z"}"#,
    ))
    .into_input()
    .unwrap();
    assert!(written.equivalent(&answered));
}
