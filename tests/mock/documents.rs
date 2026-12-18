//! The documents a broker returns, as the answers script them, shared by the tests of several kinds of answer.

use iri_rs::IriRefBuf;
use ngsi_ld::{
    model::{
        Context,
        Entity,
        Feature,
        Lossless,
        Output,
        SimplifiedEntity,
        evolution::{AggregatedTemporalEntity, SimplifiedTemporalEntity, TemporalEntity},
    },
    query::temporal_query::{AggregationMethods, TemporalQuery},
    registration::{CSourceRegistration, EntityMap},
    subscription::{Subscription, SubscriptionKind},
};

/// The vehicle `id` with the speed `speed`, in simplified representation.
pub(crate) fn simplified_vehicle(id: &str, speed: u32) -> SimplifiedEntity {
    SimplifiedEntity::parse(&format!(r#"{{"id":"{id}","type":"Vehicle","speed":{speed}}}"#)).unwrap()
}

/// The vehicle `id` with the speed `speed` and a location, as a `GeoJSON` Feature in normalized representation.
pub(crate) fn vehicle_feature(id: &str, speed: u32) -> Feature<Entity<Output>> {
    Feature::<Entity<Output>>::parse(&feature_text(id, speed), Lossless::Normalized).unwrap()
}

/// The vehicle `id` with the speed `speed` and a location, as a `GeoJSON` Feature in simplified representation.
pub(crate) fn simplified_vehicle_feature(id: &str, speed: u32) -> Feature<SimplifiedEntity> {
    let text = format!(
        r#"{{"id":"{id}","type":"Feature","geometry":{{"type":"Point","coordinates":[13.3986,52.5547]}},"properties":{{"type":"Vehicle","speed":{speed},"location":{{"type":"Point","coordinates":[13.3986,52.5547]}}}}}}"#
    );
    Feature::<SimplifiedEntity>::parse(&text).unwrap()
}

/// The vehicle `id` with the speed `speed` and a location, as a `GeoJSON` Feature carrying the `@context` of the user
/// beside its other members.
pub(crate) fn vehicle_feature_with_own_context(id: &str, speed: u32) -> Feature<Entity<Output>> {
    let mut feature = vehicle_feature(id, speed);
    feature.context = Some(user_context());
    feature
}

/// The vehicle `id` with the speed `speed` and a location, as a `GeoJSON` Feature carrying the `@context` of the user
/// in its `properties`.
pub(crate) fn vehicle_feature_with_context_in_properties(id: &str, speed: u32) -> Feature<Entity<Output>> {
    let mut feature = vehicle_feature(id, speed);
    feature.entity.context = Some(user_context());
    feature
}

/// The normalized text of `vehicle_feature(id, speed)`.
fn feature_text(id: &str, speed: u32) -> String {
    format!(
        r#"{{"id":"{id}","type":"Feature","geometry":{{"type":"Point","coordinates":[13.3986,52.5547]}},"properties":{{"type":"Vehicle","speed":{{"type":"Property","value":{speed}}},"location":{{"type":"GeoProperty","value":{{"type":"Point","coordinates":[13.3986,52.5547]}}}}}}}}"#
    )
}

/// The `@context` a broker names in a body.
pub(crate) fn user_context() -> Context {
    Context::from(IriRefBuf::new("https://example.org/context.jsonld".to_owned()).unwrap())
}

/// The window of the temporal queries: from `2018-08-01T12:00:00Z` on.
pub(crate) fn window() -> TemporalQuery {
    TemporalQuery::after("2018-08-01T12:00:00Z".parse().unwrap())
}

/// The window, aggregating the maximum.
pub(crate) fn aggregating_window() -> TemporalQuery {
    window().with_aggregation_methods("max".parse::<AggregationMethods>().unwrap())
}

/// The evolution of the speed of the vehicle `id`, as a broker returns it.
pub(crate) fn speed_evolution(id: &str) -> TemporalEntity<Output> {
    let text = format!(
        r#"{{"id":"{id}","type":"Vehicle","speed":[{{"type":"Property","value":120,"observedAt":"2018-08-01T12:03:00Z","instanceId":"urn:ngsi-ld:attribute:instance:1"}},{{"type":"Property","value":80,"observedAt":"2018-08-01T12:05:00Z","instanceId":"urn:ngsi-ld:attribute:instance:2"}}]}}"#
    );
    TemporalEntity::<Output>::parse(&text, Lossless::Normalized).unwrap()
}

/// The evolution of the speed of the vehicle `id`, in simplified temporal representation.
pub(crate) fn speed_values(id: &str) -> SimplifiedTemporalEntity {
    let text = format!(r#"{{"id":"{id}","type":"Vehicle","speed":{{"type":"Property","values":[[120,"2018-08-01T12:03:00Z"],[80,"2018-08-01T12:05:00Z"]]}}}}"#);
    SimplifiedTemporalEntity::parse(&text).unwrap()
}

/// The maximum speed of the vehicle `id`, in aggregated temporal representation.
pub(crate) fn speed_maximum(id: &str) -> AggregatedTemporalEntity {
    let text = format!(r#"{{"id":"{id}","type":"Vehicle","speed":{{"type":"Property","max":[[120,"2018-08-01T12:03:00Z","2018-08-01T12:07:00Z"]]}}}}"#);
    AggregatedTemporalEntity::parse(&text).unwrap()
}

/// A subscription of kind `K` to every vehicle, as a broker returns it.
pub(crate) fn returned_subscription<K: SubscriptionKind>() -> Subscription<Output, K> {
    Subscription::parse(concat!(
        r#"{"id":"urn:ngsi-ld:Subscription:1","type":"Subscription","entities":[{"type":"Vehicle"}],"#,
        r#""notification":{"endpoint":{"uri":"http://my.endpoint.org/notify"},"status":"ok","timesSent":3},"#,
        r#""status":"active","createdAt":"2024-04-01T10:00:00Z"}"#
    ))
    .unwrap()
}

/// A registration of a context source providing the speed of every vehicle, as a broker returns it.
pub(crate) fn returned_registration() -> CSourceRegistration<Output> {
    CSourceRegistration::parse(concat!(
        r#"{"id":"urn:ngsi-ld:ContextSourceRegistration:csr1","type":"ContextSourceRegistration","#,
        r#""information":[{"entities":[{"type":"Vehicle"}],"propertyNames":["speed"]}],"endpoint":"http://my.csource.org:1026/","#,
        r#""status":"ok","timesSent":2,"createdAt":"2024-04-01T10:00:00Z"}"#
    ))
    .unwrap()
}

/// The entity map of the vehicle, as a broker returns it.
pub(crate) fn returned_entity_map() -> EntityMap {
    EntityMap::parse(concat!(
        r#"{"id":"urn:ngsi-ld:EntityMap:1","type":"EntityMap","expiresAt":"2030-01-01T00:00:00Z","#,
        r#""entityMap":{"urn:ngsi-ld:Vehicle:A4567":["@none","urn:ngsi-ld:ContextSourceRegistration:r1"]},"#,
        r#""linkedMaps":{"urn:ngsi-ld:ContextSourceRegistration:r1":"urn:ngsi-ld:EntityMap:remote7"}}"#
    ))
    .unwrap()
}
