//! Property values written as JSON-LD value objects, in each document a broker sends.
//!
//! Clause 3.1 makes a Value a JSON value, a JSON-LD typed value or a JSON-LD structured value, a language-tagged string
//! among them. A broker compacts what it answers against the `@context` of the request (clause 5.5.7), and the Core
//! `@context` gives `value` no type mapping, so under a user `@context` with a default language or base direction,
//! JSON-LD Value Compaction (JSON-LD 1.1 API section 6.3.2, steps 4, 5 and 10) writes a string stored with neither as
//! `{"@value": "x"}`, which reads as the string and is written back bare, and a string stored with a language or a
//! direction with them, which reads as a [`TaggedString`] and is written back as the value object. A Property value
//! that is an object or an array is compacted the same way inside, at any depth.

use crate::{
    core_strings::{NULL, POINT, reads_as, vehicle},
    fixtures::{attribute, attribute_name, context, entity, entity_text, notification, representation, response},
    query_vehicles,
};
use indexmap::IndexMap;
use ngsi_ld::{
    http::operation::Operation,
    model::{
        Attribute,
        AttributeKind,
        BaseDirection,
        Change,
        CoreDatatype,
        Deletion,
        DocumentErrorKind,
        Entity,
        EntityFragment,
        ExtraMemberName,
        Input,
        InstanceDeletion,
        LocalContext,
        Lossless,
        MemberError,
        NullMember,
        Output,
        Projected,
        Representation,
        SimplifiedEntity,
        SimplifiedValue,
        TaggedString,
        TypedValue,
        Value,
        ValueError,
        evolution::{AggregatedTemporalEntity, AggregationMethod, SimplifiedTemporalEntity, TemporalValues},
    },
    query::SelectorType,
    registration::{CSourceRegistration, ContextSourcePropertyName, RegistrationFragment},
    subscription::Notification,
};
use pretty_assertions::assert_eq;

/// The two lossless forms.
const FORMS: [Lossless; 2] = [Lossless::Normalized, Lossless::Concise];

/// The member `name` holding a Property whose value is `value`, in `form`.
fn property(form: Lossless, name: &str, value: &str) -> String {
    match form {
        Lossless::Normalized => format!(r#""{name}":{{"type":"Property","value":{value}}}"#),
        Lossless::Concise => format!(r#""{name}":{value}"#),
    }
}

/// The value of the Property `name` of `entity`.
fn property_value<'e>(entity: &'e Entity<Output>, name: &str) -> &'e Value {
    let Attribute::Property(property) = attribute(entity, name) else {
        panic!("expected the Property {name}")
    };
    property.value()
}

/// The simplified value of the attribute `name` of `entity`.
fn simplified_value<'e>(entity: &'e SimplifiedEntity, name: &str) -> &'e SimplifiedValue {
    entity.attributes.get(&attribute_name(name)).unwrap()
}

/// Writes a simplified entity.
fn simplified_text(entity: &SimplifiedEntity) -> String {
    entity.render().to_string()
}

/// The language tag `text`.
fn tag(text: &str) -> langtag::LangTagBuf {
    text.parse().unwrap()
}

/// An object of `members`, in order.
fn object<const N: usize>(members: [(&str, Value); N]) -> Value {
    Value::from(members.into_iter().map(|(name, value)| (name.to_owned(), value)).collect::<IndexMap<_, _>>())
}

/// Asserts that the Property `name` holding `written` reads, in each lossless form and in simplified representation,
/// as `expected`, and is written back as `rendered`.
fn assert_property_value_reads_as(written: &str, expected: &Value, rendered: &str) {
    for form in FORMS {
        let text = vehicle(&property(form, "name", written));
        let read = entity(form)(&text).unwrap_or_else(|error| panic!("{text}: {error:?}"));
        assert_eq!(property_value(&read, "name"), expected, "{text}");
        assert_eq!(entity_text(form)(&read), vehicle(&property(form, "name", rendered)), "{text}");
    }
    let text = vehicle(&format!(r#""name":{written}"#));
    let read = SimplifiedEntity::parse(&text).unwrap_or_else(|error| panic!("{text}: {error:?}"));
    assert_eq!(simplified_value(&read, "name"), &SimplifiedValue::Value(expected.clone()), "{text}");
    assert_eq!(simplified_text(&read), vehicle(&format!(r#""name":{rendered}"#)), "{text}");
}

/// JSON-LD 1.1 API section 6.3.2 step 10: a string with neither a language nor a direction is written as a value
/// object only under a default language or direction, and is the string itself.
#[test]
fn a_value_object_holding_a_plain_string_reads_as_the_string_and_is_written_bare_in_each_representation() {
    assert_property_value_reads_as(r#"{"@value":"x"}"#, &Value::Text("x".to_owned()), r#""x""#);
}

#[test]
fn a_language_tagged_string_reads_as_the_tagged_string_and_is_written_as_the_value_object() {
    let written = r#"{"@value":"x","@language":"fr"}"#;
    let expected = Value::TaggedString(TaggedString::new("x", tag("fr")));
    assert_property_value_reads_as(written, &expected, written);
    assert_eq!(expected, Value::from(TaggedString::new("x", tag("fr"))));
    assert_eq!(expected.to_string(), written);
    assert!(expected.is_tagged_string());
}

/// W3C JSON-LD 1.1 section 4.2.4.1 annotates a string, or a language-tagged string, with its base direction.
#[test]
fn a_string_with_a_base_direction_reads_as_a_tagged_string_with_or_without_a_language() {
    for (written, expected) in [
        (r#"{"@value":"x","@direction":"rtl"}"#, TaggedString::directed("x", BaseDirection::Rtl)),
        (
            r#"{"@value":"x","@language":"ar","@direction":"rtl"}"#,
            TaggedString::new("x", tag("ar")).with_direction(BaseDirection::Rtl),
        ),
    ] {
        assert_property_value_reads_as(written, &Value::TaggedString(expected), written);
    }
}

#[test]
fn a_tagged_string_in_another_member_order_reads_as_the_same_and_is_written_value_first() {
    let read = entity(Lossless::Normalized)(&vehicle(&property(
        Lossless::Normalized,
        "name",
        r#"{"@direction":"rtl","@language":"ar","@value":"x"}"#,
    )))
    .unwrap();
    assert_eq!(
        property_value(&read, "name").to_string(),
        r#"{"@value":"x","@language":"ar","@direction":"rtl"}"#
    );
}

/// A Property value that is an object is a node object, and an array a set of values, so compaction writes every
/// string they hold the same way, at any depth.
#[test]
fn value_objects_inside_arrays_and_objects_read_at_any_depth() {
    let dutch = || Value::TaggedString(TaggedString::new("y", tag("nl")));
    let english = || Value::TaggedString(TaggedString::new("b", tag("en")));
    for (written, expected, rendered) in [
        (r#"["a",{"@value":"b"}]"#, Value::from(vec!["a", "b"]), r#"["a","b"]"#),
        (
            r#"{"street":{"@value":"x"},"city":{"@value":"y","@language":"nl"}}"#,
            object([("street", Value::from("x")), ("city", dutch())]),
            r#"{"street":"x","city":{"@value":"y","@language":"nl"}}"#,
        ),
        (
            r#"[{"street":{"@value":"x"},"tags":["a",{"@value":"b","@language":"en"}]}]"#,
            Value::Array(vec![object([
                ("street", Value::from("x")),
                ("tags", Value::Array(vec![Value::from("a"), english()])),
            ])]),
            r#"[{"street":"x","tags":["a",{"@value":"b","@language":"en"}]}]"#,
        ),
    ] {
        assert_property_value_reads_as(written, &expected, rendered);
    }
}

/// The simplified representation reads a bare geometry as a geometry, a string clause 4.7.2 lets carry one included;
/// the value object of that plain string is the same string, and a tagged string is no geometry.
#[test]
fn a_simplified_geometry_string_written_as_a_plain_value_object_reads_as_the_geometry() {
    let member = |value: &str| vehicle(&format!(r#""position":{value}"#));
    let read = reads_as(
        &member(&format!(r#"{{"@value":{POINT}}}"#)),
        &member(POINT),
        SimplifiedEntity::parse,
        simplified_text,
    );
    assert!(simplified_value(&read, "position").is_geometry());
    let tagged = format!(r#"{{"@value":{POINT},"@language":"en"}}"#);
    let read = SimplifiedEntity::parse(&member(&tagged)).unwrap();
    assert!(matches!(simplified_value(&read, "position"), SimplifiedValue::Value(value) if value.is_tagged_string()));
    assert_eq!(simplified_text(&read), member(&tagged));
}

#[test]
fn the_items_of_a_value_list_read_as_values() {
    let text = vehicle(r#""l":{"type":"ListProperty","valueList":[{"@value":"a"},1]}"#);
    let read = reads_as(
        &text,
        &vehicle(r#""l":{"type":"ListProperty","valueList":["a",1]}"#),
        entity(Lossless::Normalized),
        entity_text(Lossless::Normalized),
    );
    let Attribute::ListProperty(list) = attribute(&read, "l") else {
        panic!("expected a ListProperty")
    };
    assert_eq!(list.value_list(), [Value::from("a"), Value::from(1)]);
}

#[test]
fn the_previous_value_and_the_previous_value_list_of_a_notification_read_as_values() {
    let members = |previous: &str, list: &str| {
        notification(&vehicle(&format!(
            r#""name":{{"type":"Property","value":"y","previousValue":{previous}}},"l":{{"type":"ListProperty","valueList":["b"],"previousValueList":{list}}}"#
        )))
    };
    let french = r#"{"@value":"c","@language":"fr"}"#;
    let read = reads_as(
        &members(r#"{"@value":"x"}"#, &format!(r#"[{{"@value":"a"}},{french}]"#)),
        &members(r#""x""#, &format!(r#"["a",{french}]"#)),
        |text| Notification::<Vec<Entity<Output>>>::parse(text, Lossless::Normalized),
        |notification| notification.render(Lossless::Normalized).to_string(),
    );
    let [vehicle] = read.data().as_slice() else { panic!("expected one entity") };
    let Attribute::Property(name) = attribute(vehicle, "name") else {
        panic!("expected a Property")
    };
    assert_eq!(name.output().previous_value, Some(Value::from("x")));
    let Attribute::ListProperty(list) = attribute(vehicle, "l") else {
        panic!("expected a ListProperty")
    };
    assert_eq!(
        list.output().previous_value_list,
        Some(vec![Value::from("a"), Value::from(TaggedString::new("c", tag("fr")))])
    );
}

#[test]
fn a_simplified_temporal_value_reads_as_a_value() {
    let pair = |value: &str| vehicle(&format!(r#""name":{{"type":"Property","values":[[{value},"2024-05-01T10:00:00Z"]]}}"#));
    let read = reads_as(&pair(r#"{"@value":"x"}"#), &pair(r#""x""#), SimplifiedTemporalEntity::parse, |entity| {
        entity.render().to_string()
    });
    let Some(TemporalValues::Property(points)) = read.attributes.get(&attribute_name("name")) else {
        panic!("expected the values of a Property")
    };
    assert_eq!(points.iter().map(|point| &point.value).collect::<Vec<_>>(), [&Value::from("x")]);
}

#[test]
fn an_aggregated_value_reads_as_a_value() {
    let period = |value: &str| {
        vehicle(&format!(
            r#""name":{{"type":"Property","max":[[{value},"2024-05-01T10:00:00Z","2024-05-01T11:00:00Z"]]}}"#
        ))
    };
    let read = reads_as(&period(r#"{"@value":"x"}"#), &period(r#""x""#), AggregatedTemporalEntity::parse, |entity| {
        entity.render().to_string()
    });
    let periods = &read.attributes.get(&attribute_name("name")).unwrap().methods[&AggregationMethod::Max];
    assert_eq!(periods.iter().map(|period| &period.value).collect::<Vec<_>>(), [&Value::from("x")]);
}

#[test]
fn a_context_source_property_of_a_registration_reads_as_a_value() {
    let registration = |note: &str, label: &str| {
        format!(
            r#"{{"id":"urn:ngsi-ld:ContextSourceRegistration:r1","type":"ContextSourceRegistration","information":[{{"entities":[{{"type":"Device"}}]}}],"endpoint":"http://example.org/","note":{note},"label":{label}}}"#
        )
    };
    let german = r#"{"@value":"y","@language":"de"}"#;
    let read = reads_as(
        &registration(r#"{"@value":"x"}"#, german),
        &registration(r#""x""#, german),
        CSourceRegistration::<Output>::parse,
        |registration| registration.render().to_string(),
    );
    let property = |name: &str| read.properties().get(&name.parse::<ContextSourcePropertyName>().unwrap()).unwrap();
    assert_eq!(property("note"), &Value::from("x"));
    assert_eq!(property("label"), &Value::from(TaggedString::new("y", tag("de"))));
}

/// A Context Source Property takes any value, a string among them, so the URI of the NGSI-LD Null deletes it (clause
/// 5.5.8); written as a value object with a language it is a tagged string, and no URI.
#[test]
fn a_registration_fragment_deletes_a_context_source_property_with_the_null_written_as_a_value_object_with_no_tag() {
    let fragment = |null: &str| format!(r#"{{"note":{null}}}"#);
    let read = reads_as(
        &fragment(r#"{"@value":"urn:ngsi-ld:null"}"#),
        &fragment(NULL),
        RegistrationFragment::parse,
        |fragment| fragment.render().to_string(),
    );
    assert_eq!(read.render().to_string(), fragment(NULL));
    let tagged = fragment(r#"{"@value":"urn:ngsi-ld:null","@language":"fr"}"#);
    let kept = RegistrationFragment::parse(&tagged).unwrap();
    assert_eq!(kept.render().to_string(), tagged);
    assert_ne!(kept, read);
}

#[test]
fn a_fragment_deletes_an_instance_with_the_null_written_as_a_value_object_as_with_the_bare_null() {
    for (member, kind) in [
        (r#""name":{"type":"Property","value":%}"#, AttributeKind::Property),
        (r#""l":{"type":"ListProperty","valueList":[%]}"#, AttributeKind::ListProperty),
    ] {
        let fragment = |null: &str| format!("{{{}}}", member.replace('%', null));
        let read = reads_as(
            &fragment(r#"{"@value":"urn:ngsi-ld:null"}"#),
            &fragment(NULL),
            |text| EntityFragment::<Projected>::parse(text, Lossless::Normalized),
            |fragment| fragment.render(Lossless::Normalized).to_string(),
        );
        let (_, instances) = read.attributes.iter().next().unwrap();
        let change = instances.first();
        assert_eq!(change, &Change::Delete(Deletion::Instance(InstanceDeletion::new(kind))), "{member}");
    }
}

/// Clause 5.5.4 refuses the NGSI-LD Null as a member of a Property value in a request.
#[test]
fn a_request_refuses_the_null_written_as_a_value_object_inside_a_property_value_as_it_refuses_the_bare_null() {
    for null in [NULL, r#"{"@value":"urn:ngsi-ld:null"}"#] {
        let text = vehicle(&format!(r#""address":{{"type":"Property","value":{{"country":{null}}}}}"#));
        let error = Entity::<Input>::parse(&text, Lossless::Normalized).unwrap_err();
        assert!(
            matches!(
                error.kind,
                DocumentErrorKind::NgsiLdNull {
                    member: NullMember::ValueMember
                }
            ),
            "{text}: {error:?}"
        );
    }
}

/// Clause 5.8.6 writes a deleted attribute as its name and the NGSI-LD Null; under a user term with no type mapping,
/// compaction under a default language writes that string as a value object.
#[test]
fn a_notification_of_a_deleted_user_term_attribute_reads_the_null_written_as_a_value_object_in_each_representation() {
    let member = |null: &str| vehicle(&format!(r#""speed":{null}"#));
    let written = member(r#"{"@value":"urn:ngsi-ld:null"}"#);
    for form in FORMS {
        let read = reads_as(
            &notification(&written),
            &notification(&member(NULL)),
            |text| Notification::<Vec<Entity<Output>>>::parse(text, form),
            |notification| notification.render(form).to_string(),
        );
        let [vehicle] = read.data().as_slice() else { panic!("expected one entity") };
        assert!(attribute(vehicle, "speed").is_deleted(), "{form:?}");
    }
    let simplified = reads_as(
        &notification(&written),
        &notification(&member(NULL)),
        Notification::<Vec<SimplifiedEntity>>::parse,
        |notification| notification.render().to_string(),
    );
    let [vehicle] = simplified.data().as_slice() else {
        panic!("expected one entity")
    };
    assert!(simplified_value(vehicle, "speed").is_deleted());
}

#[test]
fn a_fragment_deletes_a_user_term_attribute_with_the_null_written_as_a_value_object() {
    for form in FORMS {
        let read = reads_as(
            r#"{"speed":{"@value":"urn:ngsi-ld:null"}}"#,
            &format!(r#"{{"speed":{NULL}}}"#),
            |text| EntityFragment::<Projected>::parse(text, form),
            |fragment| fragment.render(form).to_string(),
        );
        let change = read.attributes.get(&attribute_name("speed")).unwrap().first();
        assert_eq!(change, &Change::Delete(Deletion::Member), "{form:?}");
    }
}

/// The NGSI-LD Null is a URI (clause 4.5.0); a string that carries a language is a language-tagged string whatever its
/// text, so it neither deletes nor is refused, and as an attribute it is no attribute in normalized representation.
#[test]
fn a_tagged_string_holding_the_text_of_the_null_is_no_null() {
    let tagged = r#"{"@value":"urn:ngsi-ld:null","@language":"fr"}"#;
    let expected = Value::from(TaggedString::new("urn:ngsi-ld:null", tag("fr")));
    let request = vehicle(&property(Lossless::Normalized, "name", tagged));
    let read = Entity::<Input>::parse(&request, Lossless::Normalized).unwrap();
    assert_eq!(read.render(Representation::Normalized).to_string(), request);
    let concise = entity(Lossless::Concise)(&vehicle(&format!(r#""speed":{tagged}"#))).unwrap();
    assert_eq!(property_value(&concise, "speed"), &expected);
    assert!(!attribute(&concise, "speed").is_deleted());
    assert!(entity(Lossless::Normalized)(&vehicle(&format!(r#""speed":{tagged}"#))).is_err());
}

#[test]
fn a_typed_value_the_json_null_literal_and_a_json_literal_read_as_their_own_forms() {
    let date_time = Value::Typed(TypedValue::try_new(CoreDatatype::DateTime, "2018-12-04T12:00:00Z").unwrap());
    for (written, expected, rendered) in [
        (
            r#"{"@type":"DateTime","@value":"2018-12-04T12:00:00Z"}"#,
            date_time.clone(),
            r#"{"@type":"DateTime","@value":"2018-12-04T12:00:00Z"}"#,
        ),
        (
            r#"{"type":"DateTime","@value":"2018-12-04T12:00:00Z"}"#,
            date_time,
            r#"{"@type":"DateTime","@value":"2018-12-04T12:00:00Z"}"#,
        ),
        (r#"{"type":"@json","@value":null}"#, Value::JsonNull, r#"{"@type":"@json","@value":null}"#),
        (
            r#"{"@type":"@json","@value":{"a":1}}"#,
            object([("@type", Value::from("@json")), ("@value", object([("a", Value::from(1))]))]),
            r#"{"@type":"@json","@value":{"a":1}}"#,
        ),
        (
            r#"{"@type":"Date","@value":"2024-1-1"}"#,
            object([("@type", Value::from("Date")), ("@value", Value::from("2024-1-1"))]),
            r#"{"@type":"Date","@value":"2024-1-1"}"#,
        ),
    ] {
        let text = vehicle(&property(Lossless::Normalized, "name", written));
        let read = entity(Lossless::Normalized)(&text).unwrap();
        assert_eq!(property_value(&read, "name"), &expected, "{written}");
        assert_eq!(
            entity_text(Lossless::Normalized)(&read),
            vehicle(&property(Lossless::Normalized, "name", rendered))
        );
    }
}

/// JSON-LD neither expands nor compacts what a JSON literal holds (JSON-LD 1.1 API sections 5.1.2 step 13.4.7.1 and
/// 6.3.2 step 8), so a value object inside one is data.
#[test]
fn a_value_object_inside_a_json_literal_is_the_object_written() {
    let written = r#"{"@type":"@json","@value":{"a":{"@value":"x"},"b":[{"@value":"y","@language":"fr"}]}}"#;
    let text = vehicle(&property(Lossless::Normalized, "name", written));
    let read = entity(Lossless::Normalized)(&text).unwrap();
    let held = object([
        ("a", object([("@value", Value::from("x"))])),
        (
            "b",
            Value::Array(vec![object([("@value", Value::from("y")), ("@language", Value::from("fr"))])]),
        ),
    ]);
    assert_eq!(property_value(&read, "name"), &object([("@type", Value::from("@json")), ("@value", held)]));
    assert_eq!(entity_text(Lossless::Normalized)(&read), text);
}

/// The Core `@context` maps `json`, `previousJson`, `problemDetails` and `contextSourceExtras` to `@json` and takes
/// absolute precedence (clause 5.5.7), so a member of an object Property value with one of those names holds a JSON
/// literal, which compaction writes bare (JSON-LD 1.1 API section 6.3.2 step 8): a value object in it is data.
#[test]
fn a_member_a_core_term_maps_to_json_holds_the_object_written_inside_a_property_value() {
    for term in ["json", "previousJson", "problemDetails", "contextSourceExtras"] {
        let held = || object([("@value", Value::from("w"))]);
        let written = format!(r#"{{"{term}":{{"@value":"w"}},"other":{{"@value":"x"}}}}"#);
        let rendered = format!(r#"{{"{term}":{{"@value":"w"}},"other":"x"}}"#);
        let expected = object([(term, held()), ("other", Value::from("x"))]);
        let normalized = vehicle(&property(Lossless::Normalized, "name", &written));
        let read = entity(Lossless::Normalized)(&normalized).unwrap();
        assert_eq!(property_value(&read, "name"), &expected, "{term}");
        assert_eq!(
            entity_text(Lossless::Normalized)(&read),
            vehicle(&property(Lossless::Normalized, "name", &rendered)),
            "{term}"
        );
        let list = vehicle(&format!(r#""name":{{"type":"Property","value":[{{"{term}":[{{"@value":"w"}}]}}]}}"#));
        let read = entity(Lossless::Normalized)(&list).unwrap();
        let held = Value::Array(vec![held()]);
        assert_eq!(property_value(&read, "name"), &Value::Array(vec![object([(term, held)])]), "{term}");
        assert_eq!(entity_text(Lossless::Normalized)(&read), list, "{term}");
        let concise = vehicle(&format!(r#""name":{{"value":{written}}}"#));
        let read = entity(Lossless::Concise)(&concise).unwrap();
        assert_eq!(property_value(&read, "name"), &expected, "{term}");
        let written_back = entity_text(Lossless::Concise)(&read);
        assert!(written_back.contains(&rendered), "{term}: {written_back}");
        assert_eq!(entity(Lossless::Concise)(&written_back).unwrap(), read, "{term}");
    }
}

/// The `json` member is a JSON literal of its own (clause 4.5.24.2), carried verbatim.
#[test]
fn a_json_property_keeps_a_value_object_as_its_json_literal() {
    let text = vehicle(r#""config":{"type":"JsonProperty","json":{"@value":"x"}}"#);
    let read = entity(Lossless::Normalized)(&text).unwrap();
    let Attribute::JsonProperty(config) = attribute(&read, "config") else {
        panic!("expected a JsonProperty")
    };
    assert_eq!(config.json().to_string(), r#"{"@value":"x"}"#);
    assert_eq!(entity_text(Lossless::Normalized)(&read), text);
}

/// JSON-LD expansion refuses these value objects or keeps data a Value has no form for (JSON-LD 1.1 API section
/// 5.1.2, steps 13.4.8 to 13.4.10 and 15), and Value Compaction writes a non-string `@value` bare (section 6.3.2,
/// step 9): each reads as the object written.
#[test]
fn an_object_that_is_no_value_object_holding_a_string_reads_as_the_object_written() {
    for (written, expected) in [
        (
            r#"{"@value":"x","@language":5}"#,
            object([("@value", Value::from("x")), ("@language", Value::from(5))]),
        ),
        (
            r#"{"@value":"x","@direction":"up"}"#,
            object([("@value", Value::from("x")), ("@direction", Value::from("up"))]),
        ),
        (r#"{"@value":"x","other":1}"#, object([("@value", Value::from("x")), ("other", Value::from(1))])),
        (
            r#"{"@value":"x","@index":"i"}"#,
            object([("@value", Value::from("x")), ("@index", Value::from("i"))]),
        ),
        (
            r#"{"@value":"x","@language":"not a tag"}"#,
            object([("@value", Value::from("x")), ("@language", Value::from("not a tag"))]),
        ),
        (r#"{"@value":5}"#, object([("@value", Value::from(5))])),
        (r#"{"@value":true}"#, object([("@value", Value::from(true))])),
    ] {
        let text = vehicle(&property(Lossless::Normalized, "name", written));
        let read = entity(Lossless::Normalized)(&text).unwrap_or_else(|error| panic!("{written}: {error:?}"));
        assert_eq!(property_value(&read, "name"), &expected, "{written}");
        assert_eq!(entity_text(Lossless::Normalized)(&read), text, "{written}");
    }
}

#[test]
fn a_value_object_that_repeats_a_member_is_refused() {
    for written in [r#"{"@value":"x","@value":"y"}"#, r#"{"@value":"x","@language":"fr","@language":"de"}"#] {
        let error = entity(Lossless::Normalized)(&vehicle(&property(Lossless::Normalized, "name", written))).unwrap_err();
        assert!(
            matches!(
                error.kind,
                DocumentErrorKind::Member(MemberError::Value {
                    source: ValueError::DuplicateMember
                })
            ),
            "{written}: {error:?}"
        );
    }
}

/// Clauses 5.13.2.4 and 5.13.4.4 store and serve the document uncompacted.
#[test]
fn a_member_beside_the_context_of_a_stored_context_keeps_a_value_object_as_the_object_written() {
    let text = r#"{"@context":{"speed":"https://example.org/speed"},"note":{"@value":"x"},"tag":{"@value":"y","@language":"fr"}}"#;
    let read = LocalContext::parse(text).unwrap();
    let member = |name: &str| read.extra_members.get(&name.parse::<ExtraMemberName>().unwrap()).unwrap();
    assert_eq!(member("note"), &object([("@value", Value::from("x"))]));
    assert_eq!(member("tag"), &object([("@value", Value::from("y")), ("@language", Value::from("fr"))]));
    assert_eq!(read.render().to_string(), text);
}

/// A canonical entity holding a plain and a tagged string Property value.
fn canonical(form: Lossless) -> String {
    let members = [
        property(form, "name", r#""x""#),
        property(form, "label", r#"{"@value":"y","@language":"fr","@direction":"ltr"}"#),
        property(form, "address", r#"{"street":"z","city":{"@value":"w","@language":"nl"}}"#),
    ];
    vehicle(&members.join(","))
}

#[test]
fn a_canonical_entity_with_plain_and_tagged_strings_round_trips_byte_for_byte_in_both_lossless_forms() {
    for form in FORMS {
        let text = canonical(form);
        let read = entity(form)(&text).unwrap();
        assert_eq!(read.render(representation(form)).to_string(), text);
    }
}

/// The concise reader takes a `value` that is a geometry written as a string, a value object holding it included, for
/// the value of a `GeoProperty` (clauses 4.7.2 and 5.2.5), so the writer keeps the `type` of a Property holding one.
#[test]
fn a_property_whose_text_is_a_geometry_keeps_its_type_in_concise_form_with_or_without_a_language() {
    for value in [POINT.to_owned(), format!(r#"{{"@value":{POINT},"@language":"en"}}"#)] {
        let text = vehicle(&format!(r#""name":{{"type":"Property","value":{value},"observedAt":"2024-05-01T10:00:00Z"}}"#));
        let read = entity(Lossless::Concise)(&text).unwrap();
        assert!(matches!(attribute(&read, "name"), Attribute::Property(_)), "{value}");
        assert_eq!(entity_text(Lossless::Concise)(&read), text, "{value}");
        assert_eq!(entity(Lossless::Concise)(&entity_text(Lossless::Concise)(&read)).unwrap(), read, "{value}");
    }
}

/// The entity of `canonical` with its plain strings written as value objects.
fn compacted(form: Lossless) -> String {
    canonical(form).replace(r#""x""#, r#"{"@value":"x"}"#).replace(r#""z""#, r#"{"@value":"z"}"#)
}

#[test]
fn a_notification_of_entities_with_values_written_as_value_objects_reads_in_full() {
    for form in FORMS {
        reads_as(
            &notification(&compacted(form)),
            &notification(&canonical(form)),
            |text| Notification::<Vec<Entity<Output>>>::parse(text, form),
            |notification| notification.render(form).to_string(),
        );
    }
}

#[test]
fn a_page_of_entities_with_values_written_as_value_objects_decodes_in_full() {
    let entity_type: SelectorType = "Vehicle".parse().unwrap();
    let first = r#"{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle","speed":{"type":"Property","value":80}}"#;
    let decode = |vehicle: &str| {
        query_vehicles(Some(&entity_type), None, Lossless::Normalized)
            .decode(&context(), response(200, &[], &format!("[{first},{vehicle}]")))
            .unwrap()
    };
    let page = decode(&compacted(Lossless::Normalized));
    assert_eq!(page.items(), decode(&canonical(Lossless::Normalized)).items());
    let [read_first, read] = page.items() else { panic!("expected two entities") };
    assert_eq!(read_first.render(Representation::Normalized).to_string(), first);
    assert_eq!(read.render(Representation::Normalized).to_string(), canonical(Lossless::Normalized));
}
