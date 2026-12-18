//! The HTTP binding of each operation: the exact request it builds, how each response is decoded, and the unchecked
//! path. Everything runs against the pure binding, with no network.
#![cfg(feature = "http")]

use ngsi_ld::{
    http::operation::{InlineJoin, QueryEntities, RetrieveEntity},
    model::{EntityId, Projected},
    query::{SelectorType, q},
};

/// `Link` fields built from typed link-values.
#[cfg(test)]
#[path = "support/links.rs"]
mod links;

/// The context source registration the registration tests send.
#[cfg(test)]
#[path = "support/context_sources.rs"]
mod context_sources;

/// Endpoints, fixtures and response construction.
#[cfg(test)]
mod fixtures {
    use crate::links::CONTEXT;
    use bytes::Bytes;
    use headers::HeaderMapExt;
    use http::{HeaderName, HeaderValue, Request, Response, StatusCode};
    use iri_rs::IriRefBuf;
    use jstrict::Value as Json;
    use ngsi_ld::{
        http::{ContextDelivery, Endpoint, ResponseContext, headers::Link},
        model::{Attribute, AttributeName, Context, DocumentError, Entity, EntityId, Input, Lossless, Output, Representation},
        query::EntitySelector,
        subscription::{Endpoint as NotificationEndpoint, NotificationParams, Subscription, SubscriptionId},
    };
    use std::{fs, str};
    use url::Url;

    /// The test endpoint, delivering the context in a `Link` header.
    pub(crate) fn endpoint() -> Endpoint {
        endpoint_with(ContextDelivery::JsonWithLink)
    }

    /// The test endpoint with a chosen context delivery.
    pub(crate) fn endpoint_with(delivery: ContextDelivery) -> Endpoint {
        Endpoint::builder()
            .base_url(Url::parse("http://broker.test/ngsi-ld/v1/").unwrap())
            .context(IriRefBuf::new(CONTEXT).unwrap())
            .context_delivery(delivery)
            .build()
            .unwrap()
    }

    /// The context of a response to a request on the default tenant, for the decoding tests that do not depend on
    /// the request.
    pub(crate) fn context() -> ResponseContext {
        let request = Request::get("http://broker.test/ngsi-ld/v1/entities").body(Bytes::new()).unwrap();
        ResponseContext::new(&request)
    }

    /// The project's vehicle fixture, as a client sends it.
    pub(crate) fn vehicle() -> Entity<Input> {
        let text = fs::read_to_string(format!("{}/tests/golden/authored/vehicle-normalized.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
        Entity::<Output>::parse(&text, Lossless::Normalized).unwrap().into_input().unwrap()
    }

    /// A subscription to every vehicle with `id` and `context`, and the mandatory members.
    pub(crate) fn vehicle_subscription(id: Option<SubscriptionId>, context: Option<Context>) -> Subscription<Input> {
        let endpoint = NotificationEndpoint::builder("http://my.endpoint.org/notify").build().unwrap();
        Subscription::builder()
            .maybe_id(id)
            .entities([EntitySelector::new("Vehicle".parse().unwrap())])
            .notification(NotificationParams::builder(endpoint).build().unwrap())
            .maybe_context(context)
            .build()
            .unwrap()
    }

    /// Parses JSON text.
    pub(crate) fn json(text: &[u8]) -> Json {
        str::from_utf8(text).unwrap().parse().unwrap()
    }

    /// A response with a status, headers and a body.
    pub(crate) fn response(status: u16, headers: &[(&HeaderName, &str)], body: &str) -> Response<Bytes> {
        let mut response = Response::new(Bytes::copy_from_slice(body.as_bytes()));
        *response.status_mut() = StatusCode::from_u16(status).unwrap();
        for &(name, value) in headers {
            response.headers_mut().append(name, HeaderValue::from_str(value).unwrap());
        }
        response
    }

    /// The value of a header, as text.
    pub(crate) fn header_value<'a>(request: &'a Request<Bytes>, name: &HeaderName) -> Option<&'a str> {
        request.headers().get(name).map(|value| value.to_str().unwrap())
    }

    /// The `Link` header of a request, read as the typed header.
    pub(crate) fn link_of(request: &Request<Bytes>) -> Option<Link> {
        request.headers().typed_get()
    }

    /// The vehicle as the body of a request, without its context.
    pub(crate) fn vehicle_body() -> Json {
        let mut body = json(vehicle().render(Representation::Normalized).to_string().as_bytes());
        // The document the fixture is read from names its context; a request body under `json-with-link` does not.
        body.as_object_mut().unwrap().remove("@context").for_each(drop);
        body
    }

    pub(crate) fn vehicle_id() -> EntityId {
        "urn:ngsi-ld:Vehicle:A4567".parse().unwrap()
    }

    /// A notification whose `data` is `entity`.
    pub(crate) fn notification(entity: &str) -> String {
        format!(
            r#"{{"id":"urn:ngsi-ld:Notification:1","type":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":[{entity}]}}"#
        )
    }

    /// Reads an entity in `form`.
    pub(crate) fn entity(form: Lossless) -> impl Fn(&str) -> Result<Entity<Output>, DocumentError> {
        move |text| Entity::<Output>::parse(text, form)
    }

    /// The representation of `form`.
    pub(crate) const fn representation(form: Lossless) -> Representation {
        match form {
            Lossless::Normalized => Representation::Normalized,
            Lossless::Concise => Representation::Concise,
        }
    }

    /// Writes an entity in the representation of `form`.
    pub(crate) fn entity_text(form: Lossless) -> impl Fn(&Entity<Output>) -> String {
        move |entity| entity.render(representation(form)).to_string()
    }

    /// The attribute name `name`.
    pub(crate) fn attribute_name(name: &str) -> AttributeName {
        name.parse().unwrap()
    }

    /// The first instance of the attribute `name` of `entity`.
    pub(crate) fn attribute<'e>(entity: &'e Entity<Output>, name: &str) -> &'e Attribute<Output> {
        entity.attribute(&name.parse().unwrap()).unwrap().first()
    }
}

/// The Retrieve Entity and Query Entities parameters.
#[cfg(test)]
#[path = "binding/query_parameters.rs"]
mod query_parameters;

/// The flags and inputs a client may state explicitly: `details=false`, `reload=false`, the members beside an added
/// context, the entity map inputs of Purge Entities and the temporal operations, and the temporal representation
/// parameter.
#[cfg(test)]
#[path = "binding/request_flags.rs"]
mod request_flags;

/// The `GeoJSON` representation.
#[cfg(test)]
#[path = "binding/geo_json.rs"]
mod geo_json;

/// Projected entities.
#[cfg(test)]
#[path = "binding/projected_entities.rs"]
mod projected_entities;

/// Projected temporal entities.
#[cfg(test)]
#[path = "binding/projected_temporal.rs"]
mod projected_temporal;

/// The entity map on the following pages of a query.
#[cfg(test)]
#[path = "binding/entity_map_pages.rs"]
mod entity_map_pages;

/// Merge Entity with a simplified fragment.
#[cfg(test)]
#[path = "binding/merge_simplified.rs"]
mod merge_simplified;

/// PATCH bodies sent as `application/merge-patch+json` (clause 6.3.4).
#[cfg(test)]
#[path = "binding/merge_patch.rs"]
mod merge_patch;

/// The batch operations.
#[cfg(test)]
#[path = "binding/batch.rs"]
mod batch;

/// The geoquery and scope query parameters.
#[cfg(test)]
#[path = "binding/geo_and_scope_queries.rs"]
mod geo_and_scope_queries;

/// The subscription operations.
#[cfg(test)]
#[path = "binding/subscriptions.rs"]
mod subscriptions;

/// The documents and helpers the context source registration tests share.
#[cfg(test)]
#[path = "binding/registration_fixtures.rs"]
mod registration_fixtures;

/// The requests of the single context source registration operations.
#[cfg(test)]
#[path = "binding/registration_requests.rs"]
mod registration_requests;

/// Query Context Source Registrations.
#[cfg(test)]
#[path = "binding/registration_queries.rs"]
mod registration_queries;

/// The responses of the context source registration operations.
#[cfg(test)]
#[path = "binding/registration_responses.rs"]
mod registration_responses;

/// The Context Source Registration Subscription operations.
#[cfg(test)]
#[path = "binding/registration_subscriptions.rs"]
mod registration_subscriptions;

/// The documents and helpers the temporal operation tests share.
#[cfg(test)]
#[path = "binding/temporal_fixtures.rs"]
mod temporal_fixtures;

/// The requests of the temporal operations.
#[cfg(test)]
#[path = "binding/temporal_requests.rs"]
mod temporal_requests;

/// The answers of the temporal operations.
#[cfg(test)]
#[path = "binding/temporal_responses.rs"]
mod temporal_responses;

/// The temporal pagination of ETSI TS 104 176 clause 6.4.7.3.
#[cfg(test)]
#[path = "binding/temporal_intervals.rs"]
mod temporal_intervals;

/// The entity type and attribute discovery operations.
#[cfg(test)]
#[path = "binding/discovery.rs"]
mod discovery;

/// The stored `@context` operations.
#[cfg(test)]
#[path = "binding/contexts.rs"]
mod contexts;

/// The entity map and source identity operations.
#[cfg(test)]
#[path = "binding/entity_maps.rs"]
mod entity_maps;

/// The snapshot operations and the snapshot specification.
#[cfg(test)]
#[path = "binding/snapshots.rs"]
mod snapshots;

/// The deprecated `attrs` parameter.
#[cfg(test)]
#[path = "binding/attrs_parameter.rs"]
mod attrs_parameter;

/// The entity selectors, `type=*`, id patterns, representation spellings and projected inline joins of Query Entities
/// and Retrieve Entity.
#[cfg(test)]
#[path = "binding/query_selection.rs"]
mod query_selection;

/// Every type and whole id patterns beyond Query Entities, the query strings of a temporal query, and the `Query`
/// document a POST query sends as its body.
#[cfg(test)]
#[path = "binding/temporal_queries.rs"]
mod temporal_queries;

/// The `local` parameter of clause 6.3.18, and the implicit locality of an operation on a snapshot.
#[cfg(test)]
#[path = "binding/locality.rs"]
mod locality;

/// The `Prefer` header of clause 6.3.6.
#[cfg(test)]
#[path = "binding/preferences.rs"]
mod preferences;

/// The `@context`, `Accept` and further headers an endpoint states on every request, and the head of every error.
#[cfg(test)]
#[path = "binding/request_overrides.rs"]
mod request_overrides;

/// Reading a notification request a broker sent.
#[cfg(test)]
#[path = "binding/notification_delivery.rs"]
mod notification_delivery;

/// Create or Update Temporal Evolution in simplified temporal representation.
#[cfg(test)]
#[path = "binding/simplified_temporal_input.rs"]
mod simplified_temporal_input;

/// The `NGSILD-Warning` header of clause 6.3.17.
#[cfg(test)]
#[path = "binding/warnings.rs"]
mod warnings;

/// The requests of the entity operations.
#[cfg(test)]
#[path = "binding/entity_requests.rs"]
mod entity_requests;

/// The responses of the entity operations.
#[cfg(test)]
#[path = "binding/entity_responses.rs"]
mod entity_responses;

/// Retrieve Attribute.
#[cfg(test)]
#[path = "binding/attribute_retrieval.rs"]
mod attribute_retrieval;

/// Retrieve Attribute Value.
#[cfg(test)]
#[path = "binding/attribute_value_retrieval.rs"]
mod attribute_value_retrieval;

/// Set Attribute Value.
#[cfg(test)]
#[path = "binding/attribute_value_setting.rs"]
mod attribute_value_setting;

/// The HEAD requests of the retrievals.
#[cfg(test)]
#[path = "binding/heads.rs"]
mod heads;

/// The unchecked path.
#[cfg(test)]
#[path = "binding/unchecked.rs"]
mod unchecked;

/// Query parameters set to text as written, removed, or undefined, through the unchecked path.
#[cfg(test)]
#[path = "binding/unchecked_query_parameters.rs"]
mod unchecked_query_parameters;

/// Value objects whose `@value` is no lexical form of their core datatype, in entities, registrations,
/// notifications and pages.
#[cfg(test)]
#[path = "binding/ill_typed_values.rs"]
mod ill_typed_values;

/// Core strings written as JSON-LD value objects in entities in each representation, their fragments, notifications
/// and pages.
#[cfg(test)]
#[path = "binding/core_strings.rs"]
mod core_strings;

/// Core strings written as JSON-LD value objects in the members of one attribute a broker writes.
#[cfg(test)]
#[path = "binding/core_string_members.rs"]
mod core_string_members;

/// Core strings written as JSON-LD value objects in the temporal evolution of an entity, in each representation.
#[cfg(test)]
#[path = "binding/core_string_evolutions.rs"]
mod core_string_evolutions;

/// Core strings written as JSON-LD value objects in subscriptions, registrations, snapshots, the queries they hold,
/// entity maps and the identity of a context source, and in their fragments.
#[cfg(test)]
#[path = "binding/core_string_documents.rs"]
mod core_string_documents;

/// Property values written as JSON-LD value objects, the plain string and the language-tagged string, at any depth and
/// in every reader of a Value, the NGSI-LD Null among them, in entities, notifications, temporal evolutions,
/// registrations and pages.
#[cfg(test)]
#[path = "binding/value_objects.rs"]
mod value_objects;

/// JSON literals in Property values and in every other reader of a Value, written with their value object or bare,
/// and the members beside the `@context` of a local context document, each kept as the JSON written.
#[cfg(test)]
#[path = "binding/json_literals.rs"]
mod json_literals;

/// Documents compacted against a user `@context` whose keyword aliases, terms for Core IRIs, default language and type
/// and container mappings spell them otherwise than the Core `@context`, read under its active context.
#[cfg(all(test, feature = "linked-data"))]
#[path = "binding/user_contexts.rs"]
mod user_contexts;

/// Retrieves the entity `id` in `format`, as complete entities, with no other parameter.
fn retrieve_entity<F>(id: &EntityId, format: F) -> RetrieveEntity<'_, F> {
    RetrieveEntity::builder().id(id).format(format).build()
}

/// Retrieves the entity `id` in `format`, as projected entities, with no other parameter.
fn retrieve_projected<F>(id: &EntityId, format: F) -> RetrieveEntity<'_, F, Option<InlineJoin>, Projected> {
    RetrieveEntity::projected_builder().id(id).format(format).build()
}

/// Queries complete entities in `format`, with no other parameter than `entity_type` and `q`.
fn query_vehicles<'a, F>(entity_type: Option<&'a SelectorType>, q: Option<&'a q::Query>, format: F) -> QueryEntities<'a, F> {
    QueryEntities::builder().maybe_entity_type(entity_type).maybe_q(q).format(format).build()
}

/// Queries projected entities in `format`, with no other parameter than `entity_type` and `q`.
fn query_projected<'a, F>(entity_type: Option<&'a SelectorType>, q: Option<&'a q::Query>, format: F) -> QueryEntities<'a, F, Projected> {
    QueryEntities::projected_builder()
        .maybe_entity_type(entity_type)
        .maybe_q(q)
        .format(format)
        .build()
}
