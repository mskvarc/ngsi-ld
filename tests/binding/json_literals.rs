//! JSON literals in NGSI-LD Values, and the members beside the `@context` of a local context document.
//!
//! Clause 4.5.0 gives the JSON literal `{"@type": "@json", "@value": null}` for a value that must be `null`: JSON-LD
//! expands no JSON literal, so the element is kept. A JSON literal holds any JSON: when the `@type` of a value object is
//! `@json`, its `@value` "may contain any value, and is treated as a JSON literal" (JSON-LD 1.1 API section 5.1.2 step
//! 15.2), `null` at any depth among it, and nothing inside it is JSON-LD. Under a term the Core `@context` maps to
//! `@json`, expansion wraps whatever the member holds as a literal (step 13.6), which compaction writes bare. Each reads
//! as a [`Value::JsonLiteral`] of the JSON written and is written back as read. Clause 5.13.2.3 has the members beside
//! `@context` in a local context document discarded, so no JSON-LD processor reads them either: each is the
//! [`RawJson`] written.

use crate::{
    core_strings::vehicle,
    fixtures::{attribute, attribute_name, endpoint, entity, entity_text, notification, representation},
    value_objects::{FORMS, assert_property_value_reads_as, object, property, property_value, raw, simplified_text, simplified_value},
};
use ngsi_ld::{
    http::{
        RequestError,
        operation::{AddContext, ArgumentError, Operation, SetAttributeValue},
    },
    model::{
        Attribute,
        AttributeName,
        Change,
        DocumentErrorKind,
        Entity,
        EntityFragment,
        EntityId,
        ExtraMemberName,
        Input,
        LocalContext,
        Lossless,
        MemberError,
        NameError,
        NullMember,
        Output,
        ProblemKind,
        Projected,
        RawJson,
        ReservedMember,
        SimplifiedEntity,
        SimplifiedValue,
        Value,
        ValueError,
        evolution::{AggregatedTemporalEntity, AggregationMethod, SimplifiedTemporalEntity, TemporalValues},
    },
    registration::{CSourceRegistration, ContextSourcePropertyName, ContextSourcePropertyNameError},
    subscription::{Notification, ReadErrorKind},
};
use pretty_assertions::assert_eq;
use std::fmt::Debug;

/// The JSON each literal of the tests holds.
const HELD: [&str; 8] = [
    r#"{"a":null}"#,
    "[1,null]",
    "null",
    "5",
    r#""x""#,
    r#""urn:ngsi-ld:null""#,
    r#"{"@value":"x"}"#,
    r#"{"a":{"b":[null,{"c":null}]}}"#,
];

/// Value objects and the JSON null literal held inside a literal, which no reader takes for a Value.
const HELD_VALUE_OBJECTS: [&str; 3] = [
    r#"{"t":{"type":"DateTime","@value":"2024-05-01T10:00:00Z"}}"#,
    r#"{"t":{"@value":"2024-05-01T10:00:00Z","@type":"DateTime"}}"#,
    r#"{"n":{"type":"@json","@value":null}}"#,
];

/// The JSON literal holding `held`, `@type` first.
fn literal(held: &str) -> String {
    format!(r#"{{"@type":"@json","@value":{held}}}"#)
}

/// Asserts that `text` reads with `parse` and is written back by `render` byte for byte; returns what it reads as.
fn round_trips<T, E: Debug>(text: &str, parse: impl Fn(&str) -> Result<T, E>, render: impl Fn(&T) -> String) -> T {
    let read = parse(text).unwrap_or_else(|error| panic!("{text}: {error:?}"));
    assert_eq!(render(&read), text);
    read
}

#[test]
fn a_json_literal_keeps_what_it_holds_in_each_representation() {
    for held in HELD {
        let expected = Value::JsonLiteral(raw(held));
        assert_property_value_reads_as(&literal(held), &expected, &literal(held));
        assert_eq!(expected.is_json_null(), held == "null", "{held}");
    }
}

/// Clause 4.4 lets a response write `@type` as the Core term `type`, which compaction writes for it (JSON-LD 1.1 API
/// section 6.1.2 step 12.2); a value object is written with the keyword, first.
#[test]
fn a_json_literal_spelled_with_the_term_type_or_value_first_reads_as_the_same_literal() {
    let canonical = literal(r#"{"a":null}"#);
    let expected = Value::JsonLiteral(raw(r#"{"a":null}"#));
    for written in [r#"{"type":"@json","@value":{"a":null}}"#, r#"{"@value":{"a":null},"@type":"@json"}"#] {
        let read = entity(Lossless::Normalized)(&vehicle(&property(Lossless::Normalized, "name", written))).unwrap();
        assert_eq!(property_value(&read, "name"), &expected, "{written}");
        assert_eq!(
            entity_text(Lossless::Normalized)(&read),
            vehicle(&property(Lossless::Normalized, "name", &canonical))
        );
        let simplified = SimplifiedEntity::parse(&vehicle(&format!(r#""name":{written}"#))).unwrap();
        assert_eq!(simplified_value(&simplified, "name"), &SimplifiedValue::Value(expected.clone()), "{written}");
        assert_eq!(simplified_text(&simplified), vehicle(&format!(r#""name":{canonical}"#)));
    }
    assert_property_value_reads_as(r#"{"@value":{"a":null},"@type":"@json"}"#, &expected, &canonical);
}

/// JSON-LD 1.1 API section 6.1.2 step 12.6 writes the `@value` of a value object as expanded, so a value object inside
/// a literal is data, with its members' spelling and order.
#[test]
fn nothing_inside_a_json_literal_is_rewritten() {
    for held in HELD_VALUE_OBJECTS {
        assert_property_value_reads_as(&literal(held), &Value::JsonLiteral(raw(held)), &literal(held));
    }
}

/// The member of an object Property value under a term the Core `@context` maps to `@json`, in normalized and
/// concise form, and the concise form the writer gives it: a concise reader takes an object with a `json` member for
/// an attribute (clause 4.5.24.3), so the writer keeps its `value`.
const CORE_TERM_MEMBERS: [(&str, &str, &str, &str); 5] = [
    (r#"{"json":{"a":null}}"#, "json", r#"{"a":null}"#, r#"{"value":{"json":{"a":null}}}"#),
    (r#"{"previousJson":[1,null]}"#, "previousJson", "[1,null]", r#"{"previousJson":[1,null]}"#),
    (
        r#"{"problemDetails":{"type":"DateTime","@value":"2024-05-01T10:00:00Z"}}"#,
        "problemDetails",
        r#"{"type":"DateTime","@value":"2024-05-01T10:00:00Z"}"#,
        r#"{"problemDetails":{"type":"DateTime","@value":"2024-05-01T10:00:00Z"}}"#,
    ),
    (
        r#"{"contextSourceExtras":null}"#,
        "contextSourceExtras",
        "null",
        r#"{"contextSourceExtras":null}"#,
    ),
    (
        r#"{"json":{"@type":"@json","@value":1}}"#,
        "json",
        r#"{"@type":"@json","@value":1}"#,
        r#"{"value":{"json":{"@type":"@json","@value":1}}}"#,
    ),
];

/// The Core `@context` takes absolute precedence (clause 5.5.7), and JSON-LD 1.1 API section 5.1.2 step 13.6 wraps the
/// value of a term mapped to `@json` as a literal, whatever it is: even an object of `@type` `@json` and `@value` is the
/// literal held.
#[test]
fn a_member_under_a_core_json_term_holds_the_literal_of_what_it_holds_at_any_depth() {
    for (value, term, held, concise) in CORE_TERM_MEMBERS {
        let expected = object([(term, Value::JsonLiteral(raw(held)))]);
        let normalized = vehicle(&property(Lossless::Normalized, "name", value));
        let read = round_trips(&normalized, entity(Lossless::Normalized), entity_text(Lossless::Normalized));
        assert_eq!(property_value(&read, "name"), &expected, "{value}");
        let read = round_trips(
            &vehicle(&format!(r#""name":{concise}"#)),
            entity(Lossless::Concise),
            entity_text(Lossless::Concise),
        );
        assert_eq!(property_value(&read, "name"), &expected, "{value}");
        let nested = vehicle(&property(Lossless::Normalized, "name", &format!("[{value}]")));
        let read = round_trips(&nested, entity(Lossless::Normalized), entity_text(Lossless::Normalized));
        assert_eq!(property_value(&read, "name"), &Value::Array(vec![expected]), "{value}");
    }
}

/// JSON-LD 1.1 API section 5.1.2 step 15.1 lets a value object hold a string `@index` beside `@type` `@json`, whose
/// `@value` holds the literal (step 15.2), written as expanded (section 6.1.2 step 12.6).
#[test]
fn the_value_of_a_json_literal_with_an_index_is_the_literal() {
    let written = r#"{"@type":"@json","@value":{"a":null},"@index":"i"}"#;
    let expected = object([
        ("@type", Value::from("@json")),
        ("@value", Value::JsonLiteral(raw(r#"{"a":null}"#))),
        ("@index", Value::from("i")),
    ]);
    assert_property_value_reads_as(written, &expected, written);
}

#[test]
fn a_json_literal_reads_in_a_value_list_and_as_the_previous_value_of_a_notification() {
    let held = || Value::JsonLiteral(raw(r#"{"a":null}"#));
    let list = vehicle(&format!(r#""l":{{"type":"ListProperty","valueList":[{},1]}}"#, literal(r#"{"a":null}"#)));
    let read = round_trips(&list, entity(Lossless::Normalized), entity_text(Lossless::Normalized));
    let Attribute::ListProperty(items) = attribute(&read, "l") else {
        panic!("expected a ListProperty")
    };
    assert_eq!(items.value_list(), [held(), Value::from(1)]);
    let previous = notification(&vehicle(&format!(
        r#""name":{{"type":"Property","value":1,"previousValue":{0}}},"l":{{"type":"ListProperty","valueList":[1],"previousValueList":[{0}]}}"#,
        literal(r#"{"a":null}"#)
    )));
    let read = round_trips(
        &previous,
        |text| Notification::<Vec<Entity<Output>>>::parse(text, Lossless::Normalized),
        |notification| notification.render(Lossless::Normalized).to_string(),
    );
    let [vehicle] = read.data().as_slice() else { panic!("expected one entity") };
    let Attribute::Property(name) = attribute(vehicle, "name") else {
        panic!("expected a Property")
    };
    assert_eq!(name.output().previous_value, Some(held()));
    let Attribute::ListProperty(list) = attribute(vehicle, "l") else {
        panic!("expected a ListProperty")
    };
    assert_eq!(list.output().previous_value_list, Some(vec![held()]));
}

#[test]
fn a_json_literal_reads_as_a_temporal_value_an_aggregated_value_and_a_context_source_property() {
    let held = || Value::JsonLiteral(raw(r#"{"a":null}"#));
    let literal = literal(r#"{"a":null}"#);
    let values = vehicle(&format!(r#""name":{{"type":"Property","values":[[{literal},"2024-05-01T10:00:00Z"]]}}"#));
    let read = round_trips(&values, SimplifiedTemporalEntity::parse, |entity| entity.render().to_string());
    let Some(TemporalValues::Property(points)) = read.attributes.get(&attribute_name("name")) else {
        panic!("expected the values of a Property")
    };
    assert_eq!(points.iter().map(|point| &point.value).collect::<Vec<_>>(), [&held()]);
    let aggregated = vehicle(&format!(
        r#""name":{{"type":"Property","max":[[{literal},"2024-05-01T10:00:00Z","2024-05-01T11:00:00Z"]]}}"#
    ));
    let read = round_trips(&aggregated, AggregatedTemporalEntity::parse, |entity| entity.render().to_string());
    let periods = &read.attributes.get(&attribute_name("name")).unwrap().methods[&AggregationMethod::Max];
    assert_eq!(periods.iter().map(|period| &period.value).collect::<Vec<_>>(), [&held()]);
    let registration = format!(
        r#"{{"id":"urn:ngsi-ld:ContextSourceRegistration:r1","type":"ContextSourceRegistration","information":[{{"entities":[{{"type":"Device"}}]}}],"endpoint":"http://example.org/","note":{literal}}}"#
    );
    let read = round_trips(&registration, CSourceRegistration::<Output>::parse, |registration| {
        registration.render().to_string()
    });
    let note: ContextSourcePropertyName = "note".parse().unwrap();
    assert_eq!(read.properties().get(&note), Some(&held()));
}

/// Clause 5.5.4 refuses the NGSI-LD Null as the value of a key value pair within a JSON object that is the right-hand
/// side of the value of a Property, and states the rule on the JSON as written: a literal is refused for the same JSON
/// as the objects and arrays that hold it. A string in an array, a member name and a `null` are no such value.
#[test]
fn a_request_property_holding_the_null_as_a_member_value_inside_a_json_literal_is_refused_and_any_other_is_kept() {
    for held in [r#""urn:ngsi-ld:null""#, r#"{"a":"urn:ngsi-ld:null"}"#, r#"{"a":[{"b":"urn:ngsi-ld:null"}]}"#] {
        let text = vehicle(&property(Lossless::Normalized, "name", &literal(held)));
        let error = Entity::<Input>::parse(&text, Lossless::Normalized).unwrap_err();
        assert!(
            matches!(
                error.kind,
                DocumentErrorKind::NgsiLdNull {
                    member: NullMember::ValueMember
                }
            ),
            "{held}: {error:?}"
        );
    }
    for held in [r#"["urn:ngsi-ld:null"]"#, r#"{"urn:ngsi-ld:null":1}"#, r#"{"a":null}"#, "null"] {
        let text = vehicle(&property(Lossless::Normalized, "name", &literal(held)));
        let read = Entity::<Input>::parse(&text, Lossless::Normalized).unwrap_or_else(|error| panic!("{held}: {error:?}"));
        assert_eq!(read.render(representation(Lossless::Normalized)).to_string(), text);
    }
}

/// The member `json` holds a literal written bare, and clause 5.5.4 states its rule on the JSON as written, so the Null
/// as the value of that member is refused as a plain string, as a literal built from it and as text read.
#[test]
fn the_null_as_the_value_of_a_member_under_a_core_json_term_is_refused_built_as_a_string_built_as_a_literal_and_read() {
    for held in [Value::from("urn:ngsi-ld:null"), Value::JsonLiteral(raw(r#""urn:ngsi-ld:null""#))] {
        let error = Entity::builder()
            .id(vehicle_id())
            .entity_type("Vehicle")
            .property("name", object([("json", held)]))
            .build()
            .unwrap_err();
        assert!(
            matches!(error.problems(), [problem] if matches!(problem.kind, ProblemKind::NgsiLdNull { member: NullMember::ValueMember })),
            "{error:?}"
        );
    }
    let text = vehicle(&property(Lossless::Normalized, "name", r#"{"json":"urn:ngsi-ld:null"}"#));
    let error = Entity::<Input>::parse(&text, Lossless::Normalized).unwrap_err();
    assert!(
        matches!(
            error.kind,
            DocumentErrorKind::NgsiLdNull {
                member: NullMember::ValueMember
            }
        ),
        "{error:?}"
    );
}

#[test]
fn a_fragment_whose_value_is_a_json_literal_of_the_null_sets_it() {
    for form in FORMS {
        let text = format!("{{{}}}", property(form, "name", &literal(r#""urn:ngsi-ld:null""#)));
        let read = round_trips(
            &text,
            |text| EntityFragment::<Projected>::parse(text, form),
            |fragment| fragment.render(form).to_string(),
        );
        let change = read.attributes.get(&attribute_name("name")).unwrap().first();
        assert!(matches!(change, Change::Set(_)), "{form:?}: {change:?}");
    }
}

#[test]
fn a_notification_of_a_json_literal_of_the_null_reports_a_property_not_a_deletion() {
    let text = notification(&vehicle(&format!(r#""name":{}"#, literal(r#""urn:ngsi-ld:null""#))));
    let read = round_trips(
        &text,
        |text| Notification::<Vec<Entity<Output>>>::parse(text, Lossless::Concise),
        |notification| notification.render(Lossless::Concise).to_string(),
    );
    let [vehicle] = read.data().as_slice() else { panic!("expected one entity") };
    assert!(!attribute(vehicle, "name").is_deleted());
    assert_eq!(property_value(vehicle, "name"), &Value::JsonLiteral(raw(r#""urn:ngsi-ld:null""#)));
}

/// ETSI TS 104 175 clause 10.2.6.4 refuses a value only fragment that holds the NGSI-LD Null anywhere, the `json` of a
/// `JsonProperty` included, and a JSON literal is searched as that `json` is.
#[test]
fn set_attribute_value_refuses_a_json_literal_holding_the_null_and_sends_any_other() {
    let id: EntityId = "urn:ngsi-ld:Vehicle:A4567".parse().unwrap();
    let name = attribute_name("speed");
    for held in [r#""urn:ngsi-ld:null""#, r#"{"a":["urn:ngsi-ld:null"]}"#] {
        let value = Value::JsonLiteral(raw(held));
        let refusal = SetAttributeValue::builder().id(&id).name(&name).value(&value).build().to_request(&endpoint());
        assert!(
            matches!(refusal, Err(RequestError::Argument(ArgumentError::NullInValue))),
            "{held}: {refusal:?}"
        );
    }
    let value = Value::JsonLiteral(raw(r#"{"a":null}"#));
    let request = SetAttributeValue::builder()
        .id(&id)
        .name(&name)
        .value(&value)
        .build()
        .to_request(&endpoint())
        .unwrap();
    assert_eq!(request.body().as_ref(), br#"{"@type":"@json","@value":{"a":null}}"#);
}

#[test]
fn a_built_json_literal_is_written_with_its_value_object_or_bare_under_a_core_json_term_and_reads_back_equal() {
    let held = || Value::JsonLiteral(raw(r#"{"a":null}"#));
    for (value, written) in [
        (Value::JsonLiteral(RawJson::null()), r#"{"@type":"@json","@value":null}"#),
        (held(), r#"{"@type":"@json","@value":{"a":null}}"#),
        (
            object([("json", held()), ("other", held())]),
            r#"{"json":{"a":null},"other":{"@type":"@json","@value":{"a":null}}}"#,
        ),
    ] {
        let built = Entity::builder()
            .id(vehicle_id())
            .entity_type("Vehicle")
            .property("name", value)
            .build()
            .unwrap();
        let text = vehicle(&property(Lossless::Normalized, "name", written));
        assert_eq!(built.render(representation(Lossless::Normalized)).to_string(), text);
        let read = Entity::<Input>::parse(&text, Lossless::Normalized).unwrap();
        assert_eq!(read, built, "{written}");
    }
}

/// The vehicle of [`vehicle`].
fn vehicle_id() -> EntityId {
    "urn:ngsi-ld:Vehicle:B9211".parse().unwrap()
}

#[test]
fn null_outside_a_json_literal_is_still_refused_and_a_literal_without_a_value_is_an_object() {
    for form in FORMS {
        for written in ["null", r#"{"a":null}"#, "[1,null]"] {
            let text = vehicle(&property(form, "name", written));
            let error = entity(form)(&text).unwrap_err();
            assert!(
                matches!(error.kind, DocumentErrorKind::Member(MemberError::Value { source: ValueError::Null })),
                "{text}: {error:?}"
            );
        }
    }
    let read = round_trips(
        &vehicle(&property(Lossless::Normalized, "name", r#"{"@type":"@json"}"#)),
        entity(Lossless::Normalized),
        entity_text(Lossless::Normalized),
    );
    assert_eq!(property_value(&read, "name"), &object([("@type", Value::from("@json"))]));
}

/// The Core `@context` is protected and maps `problemDetails` and `contextSourceExtras` to `@json` (clause 5.5.7), so
/// JSON-LD expansion reads a member with either name as a JSON literal (JSON-LD 1.1 API section 5.1.2 step 13.6): it
/// names no attribute and no Context Source Property.
#[test]
fn problem_details_and_context_source_extras_name_no_attribute_and_no_context_source_property() {
    for (name, member) in [
        ("problemDetails", ReservedMember::ProblemDetails),
        ("contextSourceExtras", ReservedMember::ContextSourceExtras),
    ] {
        assert_eq!(name.parse::<AttributeName>(), Err(NameError::Reserved { member }), "{name}");
        assert!(
            matches!(
                name.parse::<ContextSourcePropertyName>(),
                Err(ContextSourcePropertyNameError::Name { source: NameError::Reserved { member: found } }) if found == member
            ),
            "{name}"
        );
        let text = vehicle(&format!(r#""{name}":{{"a":1}}"#));
        let error = entity(Lossless::Concise)(&text).unwrap_err();
        assert!(
            matches!(
                error.kind,
                DocumentErrorKind::Member(MemberError::Name { source: NameError::Reserved { member: found } }) if found == member
            ),
            "{name}: {error:?}"
        );
        assert_eq!(error.path.to_string(), name);
        let registration = format!(
            r#"{{"id":"urn:ngsi-ld:ContextSourceRegistration:r1","type":"ContextSourceRegistration","information":[{{"entities":[{{"type":"Device"}}]}}],"endpoint":"http://example.org/","{name}":{{"a":1}}}}"#
        );
        let error = CSourceRegistration::<Output>::parse(&registration).unwrap_err();
        assert!(
            matches!(error.kind, ReadErrorKind::Member(MemberError::UnexpectedMember { .. })),
            "{name}: {error:?}"
        );
    }
}

/// Clause 5.13.2.3 has the broker discard every member beside `@context`, so each holds any JSON, kept as written.
#[test]
fn the_members_beside_the_context_of_a_local_context_document_are_the_json_written() {
    let text =
        r#"{"@context":{"speed":"https://example.org/speed"},"note":null,"when":{"type":"DateTime","@value":"2024-05-01T10:00:00Z"},"v":{"@value":"x"}}"#;
    let read = round_trips(text, LocalContext::parse, |document| document.render().to_string());
    let member = |name: &str| read.extra_members.get(&name.parse::<ExtraMemberName>().unwrap());
    assert_eq!(member("note"), Some(&RawJson::null()));
    assert_eq!(member("when"), Some(&raw(r#"{"type":"DateTime","@value":"2024-05-01T10:00:00Z"}"#)));
    assert_eq!(member("v"), Some(&raw(r#"{"@value":"x"}"#)));
    let context = read.context;
    let members = read.extra_members;
    let add = AddContext::builder().context(&context).extra_members(&members).build();
    let request = add.to_request(&endpoint()).unwrap();
    assert_eq!(request.body().as_ref(), text.as_bytes());
}

/// An entity holding each literal of [`HELD`] and [`HELD_VALUE_OBJECTS`] as a Property value, and each member under a
/// Core `@json` term of [`CORE_TERM_MEMBERS`], in the canonical spelling of `form`.
fn canonical(form: Lossless) -> String {
    let literals = HELD
        .iter()
        .chain(HELD_VALUE_OBJECTS.iter())
        .enumerate()
        .map(|(index, held)| property(form, &format!("l{index}"), &literal(held)));
    let members = CORE_TERM_MEMBERS.iter().enumerate().map(|(index, (value, _, _, concise))| match form {
        Lossless::Normalized => property(form, &format!("c{index}"), value),
        Lossless::Concise => format!(r#""c{index}":{concise}"#),
    });
    vehicle(&literals.chain(members).collect::<Vec<_>>().join(","))
}

#[test]
fn a_canonical_entity_holding_json_literals_round_trips_byte_for_byte_in_both_lossless_forms() {
    for form in FORMS {
        let read = round_trips(&canonical(form), entity(form), entity_text(form));
        assert_eq!(property_value(&read, "l2"), &Value::JsonLiteral(RawJson::null()), "{form:?}");
    }
}
