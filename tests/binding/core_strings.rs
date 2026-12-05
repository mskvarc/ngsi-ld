//! Core strings written as JSON-LD value objects in entities in each representation, their fragments, notifications
//! and pages.
//!
//! A broker compacts what it answers against the `@context` of the request (clause 5.5.7). Under a user context that
//! sets a default language or base direction, JSON-LD Value Compaction writes a string under a Core term with no type
//! mapping as `{"@value": ...}`, with any language or direction it is stored with (JSON-LD 1.1 API section 6.3.2). Each
//! such member, `unitCode`, `scope`, the `value` of a `GeoProperty` and the NGSI-LD Null among them, reads as the
//! bare string does and is written back bare. A member whose Core term has a type mapping refuses a value object, and
//! a Property value holding one reads as the object written.

use crate::{
    fixtures::{context, response},
    query_vehicles,
};
use cefact_units::UnitCode;
use ngsi_ld::{
    http::operation::Operation,
    model::{
        Attribute,
        AttributeFragment,
        AttributeName,
        Change,
        DocumentError,
        DocumentErrorKind,
        Entity,
        EntityFragment,
        InstanceDeletion,
        JsonType,
        Lossless,
        MemberChange,
        MemberError,
        Output,
        Projected,
        Representation,
        ScopeChange,
        SimplifiedEntity,
        SimplifiedValue,
        Value,
        evolution::TemporalEntity,
    },
    query::SelectorType,
    subscription::Notification,
};
use pretty_assertions::assert_eq;
use std::fmt::Debug;

/// The spellings of the JSON string `text` under a Core term with no type mapping: bare, and as a value object
/// with no tag, with a language, with a direction, and with both.
fn spellings(text: &str) -> [String; 5] {
    [
        text.to_owned(),
        format!(r#"{{"@value":{text}}}"#),
        format!(r#"{{"@value":{text},"@language":"fr"}}"#),
        format!(r#"{{"@value":{text},"@direction":"rtl"}}"#),
        format!(r#"{{"@value":{text},"@language":"fr","@direction":"rtl"}}"#),
    ]
}

/// Asserts that `document`, whose Core strings are value objects, reads as `bare`, which writes them as strings,
/// and is written back as `bare` is; returns what it reads as.
pub(crate) fn reads_as<T: PartialEq + Debug, E: Debug>(document: &str, bare: &str, parse: impl Fn(&str) -> Result<T, E>, render: impl Fn(&T) -> String) -> T {
    let expected = parse(bare).unwrap_or_else(|error| panic!("{bare}: {error:?}"));
    let read = parse(document).unwrap_or_else(|error| panic!("{document}: {error:?}"));
    assert_eq!(read, expected, "{document}");
    assert_eq!(render(&read), render(&expected), "{document}");
    read
}

/// Asserts that `template` with each spelling of the JSON string `text` in place of `%` reads as it does with the
/// bare string, and is written back as it is; returns what the bare string reads as.
pub(crate) fn reads_as_bare<T: PartialEq + Debug, E: Debug>(
    template: &str,
    text: &str,
    parse: impl Fn(&str) -> Result<T, E>,
    render: impl Fn(&T) -> String,
) -> T {
    assert!(template.contains('%'), "{template}");
    let bare = template.replace('%', text);
    for spelling in spellings(text) {
        reads_as(&template.replace('%', &spelling), &bare, &parse, &render);
    }
    parse(&bare).unwrap()
}

/// The NGSI-LD Null as a JSON string.
pub(crate) const NULL: &str = r#""urn:ngsi-ld:null""#;

/// A point written as a string (clause 4.7.2).
pub(crate) const POINT: &str = r#""{\"type\":\"Point\",\"coordinates\":[1,2]}""#;

/// A vehicle holding `member`.
pub(crate) fn vehicle(member: &str) -> String {
    format!(r#"{{"id":"urn:ngsi-ld:Vehicle:B9211","type":"Vehicle",{member}}}"#)
}

/// A notification whose `data` is `entity`.
fn notification(entity: &str) -> String {
    format!(
        r#"{{"id":"urn:ngsi-ld:Notification:1","type":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":[{entity}]}}"#
    )
}

/// Reads a vehicle in `form`.
fn entity(form: Lossless) -> impl Fn(&str) -> Result<Entity<Output>, DocumentError> {
    move |text| Entity::<Output>::parse(text, form)
}

/// The representation of `form`.
const fn representation(form: Lossless) -> Representation {
    match form {
        Lossless::Normalized => Representation::Normalized,
        Lossless::Concise => Representation::Concise,
    }
}

/// Writes an entity in the representation of `form`.
fn entity_text(form: Lossless) -> impl Fn(&Entity<Output>) -> String {
    move |entity| entity.render(representation(form)).to_string()
}

/// The attribute name `name`.
fn attribute_name(name: &str) -> AttributeName {
    name.parse().unwrap()
}

/// The attribute `name` of `entity`.
fn attribute<'e>(entity: &'e Entity<Output>, name: &str) -> &'e Attribute<Output> {
    entity.attribute(&name.parse().unwrap()).unwrap().first()
}

/// The unit code `CEL`.
fn celsius() -> UnitCode {
    "CEL".parse().unwrap()
}

#[test]
fn unit_code_reads_as_the_unit_and_is_written_as_the_bare_code_in_each_kind_and_form() {
    for (form, member) in [
        (Lossless::Normalized, r#""t":{"type":"Property","value":21,"unitCode":%}"#),
        (
            Lossless::Normalized,
            r#""t":{"type":"GeoProperty","value":{"type":"Point","coordinates":[1,2]},"unitCode":%}"#,
        ),
        (Lossless::Normalized, r#""t":{"type":"ListProperty","valueList":[21,22],"unitCode":%}"#),
        (Lossless::Concise, r#""t":{"value":21,"unitCode":%}"#),
        (Lossless::Concise, r#""t":{"value":{"type":"Point","coordinates":[1,2]},"unitCode":%}"#),
        (Lossless::Concise, r#""t":{"valueList":[21,22],"unitCode":%}"#),
    ] {
        let read = reads_as_bare(&vehicle(member), r#""CEL""#, entity(form), entity_text(form));
        let unit = match attribute(&read, "t") {
            Attribute::Property(property) => property.unit_code(),
            Attribute::GeoProperty(property) => property.unit_code(),
            Attribute::ListProperty(property) => property.unit_code(),
            other @ (Attribute::LanguageProperty(_)
            | Attribute::VocabProperty(_)
            | Attribute::JsonProperty(_)
            | Attribute::Relationship(_)
            | Attribute::ListRelationship(_)) => panic!("expected a kind that carries a unit code, got {other:?}"),
        };
        assert_eq!(unit, Some(&celsius()), "{member}");
        assert!(entity_text(form)(&read).contains(r#""unitCode":"CEL""#), "{member}");
    }
}

#[test]
fn scope_written_as_value_objects_reads_as_the_scopes_and_is_written_as_strings() {
    for (written, bare) in [
        (r#"{"@value":"/Madrid"}"#, r#""/Madrid""#),
        (r#"[{"@value":"/a"},{"@value":"/b"}]"#, r#"["/a","/b"]"#),
        (r#"["/a",{"@value":"/b"}]"#, r#"["/a","/b"]"#),
        (r#"["/a",{"@value":"/b","@language":"fr"}]"#, r#"["/a","/b"]"#),
    ] {
        let scope = |value: &str| vehicle(&format!(r#""scope":{value},"speed":{{"type":"Property","value":80}}"#));
        reads_as(&scope(written), &scope(bare), entity(Lossless::Normalized), entity_text(Lossless::Normalized));
        reads_as(&scope(written), &scope(bare), entity(Lossless::Concise), entity_text(Lossless::Concise));
        let simplified = |value: &str| vehicle(&format!(r#""scope":{value},"speed":80"#));
        reads_as(&simplified(written), &simplified(bare), SimplifiedEntity::parse, |entity| {
            entity.render().to_string()
        });
        let evolution = |value: &str| {
            vehicle(&format!(
                r#""scope":[{{"type":"Property","value":{value},"observedAt":"2024-05-01T10:00:00Z"}}]"#
            ))
        };
        reads_as(
            &evolution(written),
            &evolution(bare),
            |text| TemporalEntity::<Output>::parse(text, Lossless::Normalized),
            |entity| entity.render(Lossless::Normalized).to_string(),
        );
    }
}

/// Clause 4.7.2 lets a geometry be written as a string, which the canonical form writes back as the object.
#[test]
fn a_geoproperty_value_written_as_a_value_object_reads_as_the_geometry_its_string_holds() {
    let read = reads_as_bare(
        &vehicle(r#""location":{"type":"GeoProperty","value":%}"#),
        POINT,
        entity(Lossless::Normalized),
        entity_text(Lossless::Normalized),
    );
    let Attribute::GeoProperty(location) = attribute(&read, "location") else {
        panic!("expected a GeoProperty")
    };
    assert!(location.value().as_geometry().is_some_and(|geometry| geometry.shape().is_point()));
    assert_eq!(
        read.render(Representation::Normalized).to_string(),
        vehicle(r#""location":{"type":"GeoProperty","value":{"type":"Point","coordinates":[1,2]}}"#)
    );
    let concise = reads_as_bare(
        &vehicle(r#""location":{"value":%,"observedAt":"2024-05-01T10:00:00Z"}"#),
        POINT,
        entity(Lossless::Concise),
        entity_text(Lossless::Concise),
    );
    assert!(matches!(attribute(&concise, "location"), Attribute::GeoProperty(_)));
}

/// A deleted `GeoProperty` holds the NGSI-LD Null (clause 5.8.6). A concise attribute that names its kind is read as
/// that kind (clause 4.5.2.3), so its `value` is the `value` of a `GeoProperty` there too.
#[test]
fn a_notification_of_a_deleted_geoproperty_reads_the_null_in_either_spelling_and_form() {
    let member = r#""location":{"type":"GeoProperty","value":%,"deletedAt":"2024-05-01T10:00:00Z"}"#;
    for form in [Lossless::Normalized, Lossless::Concise] {
        let read = reads_as_bare(
            &notification(&vehicle(member)),
            NULL,
            |text| Notification::<Vec<Entity<Output>>>::parse(text, form),
            |notification| notification.render(form).to_string(),
        );
        let [vehicle] = read.data().as_slice() else { panic!("expected one entity") };
        let Attribute::GeoProperty(location) = attribute(vehicle, "location") else {
            panic!("expected a GeoProperty")
        };
        assert!(location.value().is_null());
    }
}

/// In the simplified representation (clause 4.5.4) `location` holds its geometry, which clause 4.7.2 lets a string
/// carry, or the NGSI-LD Null of a deleted attribute (clause 5.8.6), under a Core term with no type mapping.
#[test]
fn a_simplified_location_reads_its_geometry_string_and_its_null_in_either_spelling() {
    let location = attribute_name("location");
    let render = |entity: &SimplifiedEntity| entity.render().to_string();
    for member in [r#""location":%"#, r#""location":{"dataset":{"@none":%}}"#] {
        let read = reads_as_bare(&vehicle(member), POINT, SimplifiedEntity::parse, render);
        let value = read.attributes.get(&location).unwrap();
        let geometry = match value {
            SimplifiedValue::Dataset(instances) => instances.values().next().unwrap(),
            other @ (SimplifiedValue::Value(_)
            | SimplifiedValue::Geometry(_)
            | SimplifiedValue::LanguageMap(_)
            | SimplifiedValue::Vocab(_)
            | SimplifiedValue::Json(_)) => other,
        };
        assert!(geometry.is_geometry(), "{member}: {value:?}");
    }
    let read = reads_as_bare(&vehicle(r#""location":%"#), POINT, SimplifiedEntity::parse, render);
    assert_eq!(render(&read), vehicle(r#""location":{"type":"Point","coordinates":[1,2]}"#));
    let deleted = reads_as_bare(&vehicle(r#""location":%"#), NULL, SimplifiedEntity::parse, render);
    assert!(deleted.attributes.get(&location).is_some_and(SimplifiedValue::is_deleted));
}

/// The NGSI-LD Null of clause 5.8.6, `"<attr>": "urn:ngsi-ld:null"`, under `location`, `observationSpace` and
/// `operationSpace`: Core terms with no type mapping, which JSON-LD compaction under a default language writes as a
/// value object.
#[test]
fn a_deleted_core_geometry_attribute_reads_the_null_in_either_spelling_in_each_representation() {
    for name in ["location", "observationSpace", "operationSpace"] {
        let member = format!(r#""{name}":%"#);
        for form in [Lossless::Normalized, Lossless::Concise] {
            let read = reads_as_bare(
                &notification(&vehicle(&member)),
                NULL,
                |text| Notification::<Vec<Entity<Output>>>::parse(text, form),
                |notification| notification.render(form).to_string(),
            );
            let [vehicle] = read.data().as_slice() else { panic!("expected one entity") };
            assert!(
                matches!(attribute(vehicle, name), Attribute::Property(deleted) if deleted.value() == &Value::from("urn:ngsi-ld:null")),
                "{name}"
            );
        }
        let simplified = reads_as_bare(
            &notification(&vehicle(&member)),
            NULL,
            Notification::<Vec<SimplifiedEntity>>::parse,
            |notification| notification.render().to_string(),
        );
        let [vehicle] = simplified.data().as_slice() else {
            panic!("expected one entity")
        };
        assert!(vehicle.attributes.get(&attribute_name(name)).is_some_and(SimplifiedValue::is_deleted), "{name}");
        let fragment = reads_as_bare(
            &format!("{{{member}}}"),
            NULL,
            |text| EntityFragment::<Projected>::parse(text, Lossless::Normalized),
            |fragment| fragment.render(Lossless::Normalized).to_string(),
        );
        let change = fragment.attributes.get(&attribute_name(name)).unwrap().first();
        assert!(matches!(change, Change::Delete(_)), "{name}: {change:?}");
    }
}

/// An attribute under a user term is read as written: a value object there is no NGSI-LD Null.
#[test]
fn a_value_object_under_a_user_attribute_term_is_no_null() {
    let member = r#""spot":{"@value":"urn:ngsi-ld:null"}"#;
    assert!(Entity::<Output>::parse(&vehicle(member), Lossless::Normalized).is_err());
    let read = SimplifiedEntity::parse(&vehicle(member)).unwrap();
    let spot = read.attributes.get(&attribute_name("spot")).unwrap();
    assert!(matches!(spot, SimplifiedValue::Value(value) if value.is_object()));
    assert!(!spot.is_deleted());
}

#[test]
fn a_fragment_deletes_unit_code_and_scope_with_the_null_in_either_spelling() {
    let read = reads_as_bare(
        r#"{"speed":{"type":"Property","value":80,"unitCode":%}}"#,
        NULL,
        |text| EntityFragment::<Projected>::parse(text, Lossless::Normalized),
        |fragment| fragment.render(Lossless::Normalized).to_string(),
    );
    let speed = read.attributes.get(&"speed".parse().unwrap()).unwrap().first();
    let Change::Set(Attribute::Property(speed)) = speed else {
        panic!("expected a Property set, got {speed:?}")
    };
    assert_eq!(speed.unit_code(), Some(MemberChange::Delete));
    let body = reads_as_bare(
        r#"{"unitCode":%}"#,
        NULL,
        |text| Change::<AttributeFragment, InstanceDeletion>::parse(text, Lossless::Normalized),
        |body| body.render(Lossless::Normalized).to_string(),
    );
    assert!(matches!(body, Change::Set(AttributeFragment::WithoutPayload(_))));
    let scope = reads_as_bare(
        r#"{"scope":%}"#,
        NULL,
        |text| EntityFragment::<Projected>::parse(text, Lossless::Normalized),
        |fragment| fragment.render(Lossless::Normalized).to_string(),
    );
    assert_eq!(scope.scope, Some(ScopeChange::Delete));
}

/// Whether reading `text` fails because `member` is not a string.
fn not_a_string(text: &str, member: &str) -> bool {
    matches!(
        Entity::<Output>::parse(text, Lossless::Normalized).map_err(|error| error.kind),
        Err(DocumentErrorKind::Member(MemberError::WrongShape { member: found, expected: JsonType::String })) if found == member
    )
}

#[test]
fn unit_code_refuses_what_holds_no_plain_string_as_it_refuses_a_number() {
    let unit = |value: &str| vehicle(&format!(r#""temperature":{{"type":"Property","value":21,"unitCode":{value}}}"#));
    assert!(not_a_string(&unit("5"), "unitCode"));
    for value in [
        r#"{"@value":5}"#,
        r#"{"@value":"CEL","@type":"X"}"#,
        r#"{"@value":"CEL","other":1}"#,
        r#"{"@value":"CEL","@direction":"up"}"#,
        r#"{"@value":"CEL","@index":"i"}"#,
    ] {
        assert!(not_a_string(&unit(value), "unitCode"), "{value}");
    }
}

/// `observedAt` maps to `DateTime` and `datasetId` to `@id`, so compaction writes neither as a value object, and a
/// value object there is a literal of another meaning.
#[test]
fn a_member_whose_term_has_a_type_mapping_refuses_a_value_object() {
    let observed = vehicle(r#""speed":{"type":"Property","value":80,"observedAt":{"@value":"2024-05-01T10:00:00Z"}}"#);
    assert!(not_a_string(&observed, "observedAt"));
    let dataset = vehicle(r#""speed":{"type":"Property","value":80,"datasetId":{"@value":"urn:ngsi-ld:dataset:gps"}}"#);
    assert!(not_a_string(&dataset, "datasetId"));
}

#[test]
fn a_property_value_written_as_a_value_object_reads_as_the_object_written() {
    let text = vehicle(r#""brandName":{"type":"Property","value":{"@value":"Mercedes"}}"#);
    let read = Entity::<Output>::parse(&text, Lossless::Normalized).unwrap();
    let Attribute::Property(brand) = attribute(&read, "brandName") else {
        panic!("expected a Property")
    };
    assert!(brand.value().is_object());
    assert_eq!(read.render(Representation::Normalized).to_string(), text);
}

/// A vehicle carrying a unit code, a scope and a geometry string as value objects, and the same vehicle with bare
/// strings.
fn vehicles() -> (String, String) {
    let members = |unit: &str, scope: &str, point: &str| {
        vehicle(&format!(
            r#""scope":{scope},"temperature":{{"type":"Property","value":21,"unitCode":{unit}}},"location":{{"type":"GeoProperty","value":{point}}}"#
        ))
    };
    (
        members(
            r#"{"@value":"CEL","@language":"fr"}"#,
            r#"[{"@value":"/Madrid"},"/Madrid/Centro"]"#,
            &format!(r#"{{"@value":{POINT},"@direction":"ltr"}}"#),
        ),
        members(r#""CEL""#, r#"["/Madrid","/Madrid/Centro"]"#, POINT),
    )
}

#[test]
fn a_notification_of_entities_with_core_strings_as_value_objects_reads_in_full() {
    let (written, bare) = vehicles();
    reads_as(
        &notification(&written),
        &notification(&bare),
        |text| Notification::<Vec<Entity<Output>>>::parse(text, Lossless::Normalized),
        |notification| notification.render(Lossless::Normalized).to_string(),
    );
}

#[test]
fn a_page_of_entities_with_core_strings_as_value_objects_decodes_in_full() {
    let (written, bare) = vehicles();
    let entity_type: SelectorType = "Vehicle".parse().unwrap();
    let first = r#"{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle","speed":{"type":"Property","value":80}}"#;
    let decode = |vehicle: &str| {
        query_vehicles(Some(&entity_type), None, Lossless::Normalized)
            .decode(&context(), response(200, &[], &format!("[{first},{vehicle}]")))
            .unwrap()
    };
    let page = decode(&written);
    assert_eq!(page.items(), decode(&bare).items());
    let [read_first, read] = page.items() else { panic!("expected two entities") };
    assert_eq!(read_first.render(Representation::Normalized).to_string(), first);
    assert_eq!(read, &Entity::<Output>::parse(&bare, Lossless::Normalized).unwrap());
}
