//! Value objects that name a core datatype with an `@value` that is no lexical form of it (clause 4.6.3), in each
//! document a broker sends: an ill-typed literal is data (RDF 1.1 Concepts section 3.3), so each document reads in
//! full, holds the value object as the object written, and writes it back as given.

use crate::{
    fixtures::{context, response},
    query_vehicles,
    registration_fixtures::{RETRIEVED, vehicles},
};
use ngsi_ld::{
    http::{
        Page,
        operation::{Operation, QueryRegistrations},
    },
    model::{Attribute, Entity, Lossless, Output, Representation, Value},
    query::SelectorType,
    registration::{CSourceNotification, CSourceRegistration, ContextSourcePropertyName},
    subscription::Notification,
};
use pretty_assertions::assert_eq;

/// The members holding the value objects, one for each way a lexical form fails: a reduced date, a day February 2024
/// lacks, a time and a timestamp with an offset from UTC.
const MEMBERS: [(&str, &str); 4] = [
    ("day", r#"{"@type":"Date","@value":"2024-1-1"}"#),
    ("leapDay", r#"{"@type":"Date","@value":"2024-02-30"}"#),
    ("opensAt", r#"{"@type":"Time","@value":"08:00:00+01:00"}"#),
    ("installedAt", r#"{"@type":"DateTime","@value":"2024-01-01T00:00:00+00:00"}"#),
];

/// The members of `MEMBERS`, each written by `member` and joined with commas.
fn joined(member: impl Fn(&str, &str) -> String) -> String {
    MEMBERS.map(|(name, value)| member(name, value)).join(",")
}

/// A vehicle with one Property for each value object, normalized.
fn normalized_vehicle() -> String {
    let properties = joined(|name, value| format!(r#""{name}":{{"type":"Property","value":{value}}}"#));
    format!(r#"{{"id":"urn:ngsi-ld:Vehicle:B9211","type":"Vehicle",{properties}}}"#)
}

/// The vehicle of `normalized_vehicle`, concise.
fn concise_vehicle() -> String {
    let properties = joined(|name, value| format!(r#""{name}":{value}"#));
    format!(r#"{{"id":"urn:ngsi-ld:Vehicle:B9211","type":"Vehicle",{properties}}}"#)
}

/// A registration with one Context Source Property for each value object.
fn registration() -> String {
    let properties = joined(|name, value| format!(r#""{name}":{value}"#));
    format!(
        r#"{{"id":"urn:ngsi-ld:ContextSourceRegistration:r1","type":"ContextSourceRegistration","information":[{{"entities":[{{"type":"Device"}}]}}],"endpoint":"http://example.org/",{properties}}}"#
    )
}

/// Asserts that `value` is the object `written`, and is written back as it.
fn assert_written(value: &Value, written: &str) {
    assert!(value.is_object(), "{written}");
    assert_eq!(value.to_string(), written);
}

/// Asserts that `vehicle` holds each value object as the value of its Property.
fn assert_vehicle_holds_the_value_objects(vehicle: &Entity<Output>) {
    for (name, written) in MEMBERS {
        let Attribute::Property(property) = vehicle.attribute(&name.parse().unwrap()).unwrap().first() else {
            panic!("expected the Property {name}")
        };
        assert_written(property.value(), written);
    }
}

/// Asserts that `registration` holds each value object as a Context Source Property.
fn assert_registration_holds_the_value_objects(registration: &CSourceRegistration<Output>) {
    for (name, written) in MEMBERS {
        let name: ContextSourcePropertyName = name.parse().unwrap();
        assert_written(registration.properties().get(&name).unwrap(), written);
    }
}

#[test]
fn an_entity_holds_each_ill_typed_value_object_as_a_property_value_in_both_lossless_forms() {
    for (text, form, representation) in [
        (normalized_vehicle(), Lossless::Normalized, Representation::Normalized),
        (concise_vehicle(), Lossless::Concise, Representation::Concise),
    ] {
        let vehicle = Entity::<Output>::parse(&text, form).unwrap();
        assert_vehicle_holds_the_value_objects(&vehicle);
        assert_eq!(vehicle.render(representation).to_string(), text);
    }
}

#[test]
fn a_registration_holds_each_ill_typed_value_object_as_a_context_source_property() {
    let text = registration();
    let read = CSourceRegistration::<Output>::parse(&text).unwrap();
    assert_registration_holds_the_value_objects(&read);
    assert_eq!(read.render().to_string(), text);
}

#[test]
fn a_notification_of_entities_reads_in_full_with_ill_typed_value_objects() {
    let text = format!(
        r#"{{"id":"urn:ngsi-ld:Notification:1","type":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":[{}]}}"#,
        normalized_vehicle()
    );
    let notification = Notification::<Vec<Entity<Output>>>::parse(&text, Lossless::Normalized).unwrap();
    let [vehicle] = notification.data().as_slice() else {
        panic!("expected one entity")
    };
    assert_vehicle_holds_the_value_objects(vehicle);
    assert_eq!(notification.render(Lossless::Normalized).to_string(), text);
}

#[test]
fn a_context_source_notification_reads_in_full_with_ill_typed_value_objects() {
    let text = format!(
        r#"{{"id":"urn:ngsi-ld:Notification:2","type":"ContextSourceNotification","subscriptionId":"urn:ngsi-ld:Subscription:registrations","notifiedAt":"2024-05-01T10:00:00Z","triggerReason":"newlyMatching","data":[{}]}}"#,
        registration()
    );
    let notification = CSourceNotification::parse(&text).unwrap();
    let [read] = notification.data() else { panic!("expected one registration") };
    assert_registration_holds_the_value_objects(read);
    assert_eq!(notification.render().to_string(), text);
}

#[test]
fn a_page_of_entities_decodes_in_full_when_one_holds_ill_typed_value_objects() {
    let entity_type: SelectorType = "Vehicle".parse().unwrap();
    let first = r#"{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle","speed":{"type":"Property","value":80}}"#;
    let page = query_vehicles(Some(&entity_type), None, Lossless::Normalized)
        .decode(&context(), response(200, &[], &format!("[{first},{}]", normalized_vehicle())))
        .unwrap();
    let [read_first, vehicle] = page.items() else {
        panic!("expected two entities")
    };
    assert_eq!(read_first.render(Representation::Normalized).to_string(), first);
    assert_vehicle_holds_the_value_objects(vehicle);
}

#[test]
fn a_page_of_registrations_decodes_in_full_when_one_holds_ill_typed_value_objects() {
    let entity_type = vehicles();
    let query = QueryRegistrations {
        entity_type: Some(&entity_type),
        ..QueryRegistrations::default()
    };
    let page: Page<CSourceRegistration<Output>> = query
        .decode(&context(), response(200, &[], &format!("[{RETRIEVED},{}]", registration())))
        .unwrap();
    let [retrieved, read] = page.items() else {
        panic!("expected two registrations")
    };
    assert_eq!(retrieved.render().to_string(), RETRIEVED);
    assert_registration_holds_the_value_objects(read);
}
