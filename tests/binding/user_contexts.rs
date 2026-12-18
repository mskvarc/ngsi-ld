//! Documents compacted against a user `@context`, read under its active context.
//!
//! A broker compacts what it answers against the `@context` of the request (clause 5.5.7). JSON-LD compaction names
//! members and values by the terms of that context, the shortest when several map to one IRI, and writes strings
//! against its default language and base direction (JSON-LD 1.1 API sections 6.1.2, 6.2.2 and 6.3.2), so a user
//! `@context` that defines an alias of a keyword, another term for the IRI of a Core term, a default language or a type
//! or container mapping changes how a document is written. Read under the active context of that `@context`, the
//! document reads as the one compaction under the Core `@context` writes.

use crate::{
    fixtures::{attribute, context, notification, response},
    query_vehicles,
    retrieve_entity,
    value_objects::property_value,
};
use http::header::CONTENT_TYPE;
use ngsi_ld::{
    http::{BodyError, ResponseError, operation::Operation},
    linked_data::{ActiveContext, ContextProcessor},
    model::{
        Attribute,
        Context,
        ContextEntry,
        DateTime,
        DocumentErrorKind,
        Entity,
        InlineContext,
        Lossless,
        MemberError,
        Output,
        RawJson,
        TaggedString,
        Value,
    },
    query::SelectorType,
    subscription::{Notification, Subscription},
};
use pretty_assertions::assert_eq;

/// The active context of the inline `@context` `json`.
async fn active(json: &str) -> ActiveContext {
    let context = Context::Single(ContextEntry::Inline(json.parse::<InlineContext>().unwrap()));
    ContextProcessor::try_new().unwrap().process_offline(&context).await.unwrap()
}

/// The entity `text`, compacted against `active`, read in the normalized representation.
fn read(active: &ActiveContext, text: &str) -> Entity<Output> {
    Entity::<Output>::parse(&active.core_spelling(text).unwrap(), Lossless::Normalized).unwrap()
}

/// A vehicle whose one attribute, `a`, is `attribute`.
fn vehicle(attribute: &str) -> String {
    format!(r#"{{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle","a":{attribute}}}"#)
}

/// The unit code of the Property `name` of `entity`.
fn unit_code(entity: &Entity<Output>, name: &str) -> Option<String> {
    let Attribute::Property(property) = attribute(entity, name) else {
        panic!("expected the Property {name}")
    };
    property.unit_code().map(ToString::to_string)
}

#[tokio::test]
async fn a_unit_code_written_with_an_alias_of_value_reads_as_the_unit() {
    let active = active(r#"{"v": "@value", "@language": "fr"}"#).await;
    let entity = read(&active, &vehicle(r#"{"type":"Property","value":1,"unitCode":{"v":"CEL"}}"#));
    assert_eq!(unit_code(&entity, "a").as_deref(), Some("CEL"));
}

#[tokio::test]
async fn a_typed_value_written_with_an_alias_of_value_reads_as_the_typed_value() {
    let active = active(r#"{"v": "@value", "@language": "fr"}"#).await;
    let entity = read(
        &active,
        &vehicle(r#"{"type":"Property","value":{"type":"DateTime","v":"2024-05-01T10:00:00Z"}}"#),
    );
    assert_eq!(property_value(&entity, "a"), &Value::from("2024-05-01T10:00:00Z".parse::<DateTime>().unwrap()));
}

/// JSON-LD 1.1 section 4.2.4: the default language applies to every string that is not type coerced.
#[tokio::test]
async fn a_bare_string_under_a_default_language_reads_as_a_tagged_string() {
    let active = active(r#"{"@language": "fr"}"#).await;
    let entity = read(&active, &vehicle(r#"{"type":"Property","value":"Voiture"}"#));
    assert_eq!(property_value(&entity, "a"), &Value::from(TaggedString::new("Voiture", "fr".parse().unwrap())));
    let untagged = read(&active, &vehicle(r#"{"type":"Property","value":{"@value":"Voiture"}}"#));
    assert_eq!(property_value(&untagged, "a"), &Value::from("Voiture"));
}

#[tokio::test]
async fn a_member_under_a_user_term_mapped_to_json_reads_as_a_json_literal() {
    let active = active(r#"{"cfg": {"@id": "https://example.org/cfg", "@type": "@json"}}"#).await;
    let entity = read(&active, &vehicle(r#"{"type":"Property","value":{"cfg":{"@value":"w"}}}"#));
    let Value::Object(members) = property_value(&entity, "a") else {
        panic!("expected an object")
    };
    assert_eq!(members.get("cfg"), Some(&Value::JsonLiteral(r#"{"@value":"w"}"#.parse::<RawJson>().unwrap())));
}

#[tokio::test]
async fn members_named_by_aliases_of_id_and_type_and_by_terms_for_core_iris_read_as_the_core_members() {
    let active = active(r#"{"i": "@id", "t": "@type", "v": "https://uri.etsi.org/ngsi-ld/hasValue", "P": "https://uri.etsi.org/ngsi-ld/Property"}"#).await;
    let entity = read(&active, r#"{"i":"urn:ngsi-ld:Vehicle:A4567","t":"Vehicle","speed":{"t":"P","v":80}}"#);
    assert_eq!(entity.id.as_str(), "urn:ngsi-ld:Vehicle:A4567");
    assert_eq!(property_value(&entity, "speed"), &Value::from(80));
}

#[tokio::test]
async fn a_subscription_and_a_notification_read_under_their_active_context() {
    let active = active(r#"{"t": "@type", "@language": "fr"}"#).await;
    let subscription = active
        .core_spelling(
            r#"{"id":"urn:ngsi-ld:Subscription:1","t":"Subscription","entities":[{"t":"Vehicle"}],"q":"speed>50","notification":{"endpoint":{"uri":"http://my.endpoint.org/notify"}}}"#,
        )
        .unwrap();
    let subscription = Subscription::<Output>::parse(&subscription).unwrap();
    assert_eq!(subscription.q().map(ToString::to_string).as_deref(), Some("speed>50"));
    let text = active
        .core_spelling(&notification(&vehicle(r#"{"type":"Property","value":"Voiture"}"#)))
        .unwrap();
    let read = Notification::<Vec<Entity<Output>>>::parse(&text, Lossless::Normalized).unwrap();
    assert_eq!(
        property_value(&read.data()[0], "a"),
        &Value::from(TaggedString::new("Voiture", "fr".parse().unwrap()))
    );
}

/// A subscription on vehicles whose `geoQ` has the `coordinates` `coordinates`.
fn geo_subscription(coordinates: &str) -> String {
    format!(
        r#"{{"id":"urn:ngsi-ld:Subscription:1","type":"Subscription","entities":[{{"type":"Vehicle"}}],"geoQ":{{"georel":"within","geometry":"Point","coordinates":{coordinates}}},"notification":{{"endpoint":{{"uri":"http://my.endpoint.org/notify"}}}}}}"#
    )
}

/// JSON-LD 1.1 API section 6.1.2, step 12.8.7.1: under the list container of `coordinates`, compaction writes the
/// coordinates written as a string (clause 4.7.2) as the one item of an array.
#[tokio::test]
async fn geoquery_coordinates_written_as_a_string_read_under_a_default_language() {
    let active = active(r#"{"@language": "fr"}"#).await;
    let expected = Subscription::<Output>::parse(&geo_subscription("[8,40]")).unwrap();
    for coordinates in [r#"[{"@value":"[8,40]"}]"#, r#"["[8,40]"]"#] {
        let text = active.core_spelling(&geo_subscription(coordinates)).unwrap();
        assert_eq!(Subscription::<Output>::parse(&text).unwrap(), expected, "{coordinates}");
    }
}

#[tokio::test]
async fn a_response_context_reads_the_answers_under_an_active_context() {
    let active = active(r#"{"v": "@value", "@language": "fr"}"#).await;
    let id = "urn:ngsi-ld:Vehicle:A4567".parse().unwrap();
    let retrieve = retrieve_entity(&id, Lossless::Normalized);
    let body = vehicle(r#"{"type":"Property","value":"Voiture","unitCode":{"v":"CEL"}}"#);
    let retrieved = retrieve
        .decode(
            &context().with_active_context(active.clone()),
            response(200, &[(&CONTENT_TYPE, "application/json")], &body),
        )
        .unwrap();
    assert_eq!(
        property_value(retrieved.body(), "a"),
        &Value::from(TaggedString::new("Voiture", "fr".parse().unwrap()))
    );
    assert_eq!(unit_code(retrieved.body(), "a").as_deref(), Some("CEL"));
    let vehicles: SelectorType = "Vehicle".parse().unwrap();
    let query = query_vehicles(Some(&vehicles), None, Lossless::Normalized);
    let page = query
        .decode(
            &context().with_active_context(active),
            response(200, &[(&CONTENT_TYPE, "application/json")], &format!("[{body}]")),
        )
        .unwrap();
    assert_eq!(unit_code(&page.items()[0], "a").as_deref(), Some("CEL"));
}

#[tokio::test]
async fn without_an_active_context_a_response_is_read_as_written() {
    let id = "urn:ngsi-ld:Vehicle:A4567".parse().unwrap();
    let retrieve = retrieve_entity(&id, Lossless::Normalized);
    let retrieved = retrieve
        .decode(
            &context(),
            response(
                200,
                &[(&CONTENT_TYPE, "application/json")],
                &vehicle(r#"{"type":"Property","value":"Voiture"}"#),
            ),
        )
        .unwrap();
    assert_eq!(property_value(retrieved.body(), "a"), &Value::from("Voiture"));
}

#[tokio::test]
async fn values_the_container_of_the_core_term_cannot_hold_fail_the_response_as_a_document_error() {
    let active = active(r#"{"vals": "https://uri.etsi.org/ngsi-ld/hasValueList"}"#).await;
    let id = "urn:ngsi-ld:Vehicle:A4567".parse().unwrap();
    let retrieve = retrieve_entity(&id, Lossless::Normalized);
    let error = retrieve
        .decode(
            &context().with_active_context(active),
            response(200, &[(&CONTENT_TYPE, "application/json")], &vehicle(r#"{"type":"ListProperty","vals":[1,2]}"#)),
        )
        .unwrap_err();
    let ResponseError::Body { source, .. } = error else {
        panic!("expected a body error, found {error:?}")
    };
    let BodyError::Document(error) = *source else {
        panic!("expected a document error, found {source:?}")
    };
    assert!(matches!(error.kind, DocumentErrorKind::Member(MemberError::ContainerMismatch)));
    assert_eq!(error.path.to_string(), "a.vals");
}
