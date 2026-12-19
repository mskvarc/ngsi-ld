use crate::{
    answering::{assert_reads_back, assert_reads_back_on},
    documents::{
        aggregating_window,
        returned_entity_map,
        simplified_vehicle,
        simplified_vehicle_feature,
        speed_evolution,
        speed_maximum,
        speed_values,
        vehicle_feature,
        window,
    },
    fixtures::{body_json_endpoint, covered, endpoint, entity_map_location, returned_vehicle, speed, vehicle_id, vehicles},
};
use ngsi_ld::{
    http::{
        ApiEndpoint,
        BatchOutcome,
        ResultStatus,
        Retrieved,
        headers::{NgsiLdWarning, NgsiLdWarnings, SpecVersion, WarningCode},
        operation::{
            Aggregated,
            CreateEntityMap,
            CreateTemporalEntityMap,
            DeleteEntity,
            GeoJson,
            NormalizedTemporal,
            QueryMethod,
            RetrieveAttribute,
            RetrieveAttributeValue,
            RetrieveEntity,
            RetrieveTemporalEvolution,
            Simplified,
            SimplifiedTemporal,
            TemporalSelection,
            WithLocality,
        },
    },
    model::{Attribute, AttributeDocument, AttributeName, Entity, Lossless, Output, Projected, RawJson, SimplifiedEntity},
    query::Locality,
    registration::EntityMap,
    scripted::Answerable,
};
use std::fmt::Debug;
use url::Url;

/// The id of the second vehicle of a flattened join.
const B: &str = "urn:ngsi-ld:Vehicle:B9211";

/// Asserts that `operation` reads back `body` answered by a script on the endpoint `endpoint` builds, 200 with no
/// header, and 203 with the entity map, the version it was amended to and a warning.
fn assert_retrievals_read_back_on<T: Clone + Debug + PartialEq>(
    endpoint: fn() -> ApiEndpoint,
    operation: &impl Answerable<Outcome = Retrieved<T>>,
    body: impl Fn() -> T,
) {
    assert_reads_back_on(endpoint(), operation, &Retrieved::builder().body(body()).build());
    let amended = Retrieved::builder()
        .body(body())
        .status(ResultStatus::NonAuthoritativeInformation)
        .entity_map(entity_map_location())
        .preference_applied(SpecVersion::with_patch(1, 8, 1))
        .warnings(NgsiLdWarnings::new(NgsiLdWarning::new(WarningCode::MiscellaneousWarning)))
        .build();
    assert_reads_back_on(endpoint(), operation, &amended);
}

/// Asserts that `operation` reads back `body` answered by a script on the default endpoint, 200 with no header, and
/// 203 with the entity map, the version it was amended to and a warning.
fn assert_retrievals_read_back<T: Clone + Debug + PartialEq>(operation: &impl Answerable<Outcome = Retrieved<T>>, body: impl Fn() -> T) {
    assert_retrievals_read_back_on(endpoint, operation, body);
}

/// The vehicle as a broker returns it with a projection.
fn projected_vehicle(id: &str) -> Entity<Output, Projected> {
    let text = format!(r#"{{"id":"{id}","type":"Vehicle","speed":{{"type":"Property","value":80}}}}"#);
    Entity::<Output, Projected>::parse(&text, Lossless::Normalized).unwrap()
}

#[test]
fn retrieve_entity_reads_back_one_entity_in_each_lossless_representation() {
    let id = vehicle_id();
    for form in [Lossless::Normalized, Lossless::Concise] {
        let retrieve = RetrieveEntity::builder().id(&id).format(form).build();
        assert_retrievals_read_back(&retrieve, || returned_vehicle(id.as_str(), 80));
    }
}

#[test]
fn retrieve_entity_reads_back_one_simplified_entity() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Simplified).build();
    assert_retrievals_read_back(&retrieve, || simplified_vehicle(id.as_str(), 80));
}

#[test]
fn retrieve_entity_with_a_flattened_join_reads_back_every_entity_in_each_lossless_representation() {
    let id = vehicle_id();
    for form in [Lossless::Normalized, Lossless::Concise] {
        let retrieve = RetrieveEntity::flattened_builder().id(&id).format(form).build();
        assert_retrievals_read_back(&retrieve, || vec![returned_vehicle(id.as_str(), 80), returned_vehicle(B, 95)]);
    }
}

#[test]
fn retrieve_entity_with_a_flattened_join_reads_back_every_simplified_entity() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::flattened_builder().id(&id).format(Simplified).build();
    assert_retrievals_read_back(&retrieve, || vec![simplified_vehicle(id.as_str(), 80), simplified_vehicle(B, 95)]);
}

#[test]
fn a_projected_retrieve_entity_reads_back_one_entity_in_each_lossless_representation() {
    let id = vehicle_id();
    for form in [Lossless::Normalized, Lossless::Concise] {
        let retrieve = RetrieveEntity::projected_builder().id(&id).format(form).build();
        assert_retrievals_read_back(&retrieve, || projected_vehicle(id.as_str()));
    }
}

#[test]
fn a_projected_retrieve_entity_reads_back_one_simplified_entity() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::projected_builder().id(&id).format(Simplified).build();
    let vehicle = || SimplifiedEntity::parse_projected(r#"{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle","speed":80}"#).unwrap();
    assert_retrievals_read_back(&retrieve, vehicle);
}

#[test]
fn a_projected_retrieve_entity_with_a_flattened_join_reads_back_every_entity_in_each_lossless_representation() {
    let id = vehicle_id();
    for form in [Lossless::Normalized, Lossless::Concise] {
        let retrieve = RetrieveEntity::flattened_projected_builder().id(&id).format(form).build();
        assert_retrievals_read_back(&retrieve, || vec![projected_vehicle(id.as_str()), projected_vehicle(B)]);
    }
}

#[test]
fn a_projected_retrieve_entity_with_a_flattened_join_reads_back_every_simplified_entity() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::flattened_projected_builder().id(&id).format(Simplified).build();
    let vehicle = |id: &str| SimplifiedEntity::parse_projected(&format!(r#"{{"id":"{id}","type":"Vehicle","speed":80}}"#)).unwrap();
    assert_retrievals_read_back(&retrieve, || vec![vehicle(id.as_str()), vehicle(B)]);
}

#[test]
fn retrieve_entity_as_geo_json_preferring_body_json_reads_back_one_feature_in_each_lossless_representation() {
    let id = vehicle_id();
    for form in [Lossless::Normalized, Lossless::Concise] {
        let retrieve = RetrieveEntity::builder().id(&id).format(GeoJson { form, geometry_property: None }).build();
        assert_retrievals_read_back_on(body_json_endpoint, &retrieve, || vehicle_feature(id.as_str(), 80));
    }
}

#[test]
fn retrieve_entity_as_geo_json_preferring_body_json_reads_back_one_simplified_feature() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder()
        .id(&id)
        .format(GeoJson {
            form: Simplified,
            geometry_property: None,
        })
        .build();
    assert_retrievals_read_back_on(body_json_endpoint, &retrieve, || simplified_vehicle_feature(id.as_str(), 80));
}

#[test]
fn a_retrieval_limited_to_local_scope_reads_back_the_retrieval() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    assert_retrievals_read_back(&WithLocality::new(Locality::Local, &retrieve), || returned_vehicle(id.as_str(), 80));
}

#[test]
fn a_deletion_limited_to_local_scope_reads_back_the_outcome_of_the_deletion() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    assert_reads_back(&WithLocality::new(Locality::Local, &delete), &BatchOutcome::Done);
}

/// The URL of the page of the instances of the temporal evolution of the vehicle at `offset`.
fn instances_at(offset: u32) -> Url {
    Url::parse(&format!(
        "http://broker.test/ngsi-ld/v1/temporal/entities/urn:ngsi-ld:Vehicle:A4567?timerel=after&timeAt=2018-08-01T12%3A00%3A00Z&offsetN={offset}"
    ))
    .unwrap()
}

/// Asserts that `operation` reads back `body` answered 200, and answered 206 with the range it covers and the links to
/// the neighbouring pages of its instances.
fn assert_temporal_retrievals_read_back<T: Clone + Debug + PartialEq>(operation: &impl Answerable<Outcome = Retrieved<T>>, body: impl Fn() -> T) {
    assert_reads_back(operation, &Retrieved::builder().body(body()).build());
    let partial = Retrieved::builder()
        .body(body())
        .status(ResultStatus::PartialContent(covered()))
        .interval_after(instances_at(2))
        .interval_before(instances_at(0))
        .build();
    assert_reads_back(operation, &partial);
}

#[test]
fn retrieve_temporal_evolution_reads_back_a_whole_and_a_partial_evolution_in_every_temporal_representation() {
    let (id, window, aggregating) = (vehicle_id(), window(), aggregating_window());
    let normalized = RetrieveTemporalEvolution::builder()
        .id(&id)
        .selection(TemporalSelection::Query(&window))
        .format(NormalizedTemporal)
        .build();
    assert_temporal_retrievals_read_back(&normalized, || speed_evolution(id.as_str()));
    let simplified = RetrieveTemporalEvolution::builder()
        .id(&id)
        .selection(TemporalSelection::Query(&window))
        .format(SimplifiedTemporal)
        .build();
    assert_temporal_retrievals_read_back(&simplified, || speed_values(id.as_str()));
    let aggregated = RetrieveTemporalEvolution::builder()
        .id(&id)
        .selection(TemporalSelection::Query(&aggregating))
        .format(Aggregated)
        .build();
    assert_temporal_retrievals_read_back(&aggregated, || speed_maximum(id.as_str()));
}

#[test]
fn the_request_of_an_interval_link_reads_back_the_following_instances() {
    let linked = Retrieved::builder()
        .body(speed_evolution(vehicle_id().as_str()))
        .interval_after(instances_at(2))
        .build();
    let following = linked.interval_after_request().unwrap();
    assert_temporal_retrievals_read_back(&following, || speed_evolution(vehicle_id().as_str()));
}

#[test]
fn retrieve_attribute_reads_back_the_attribute() {
    let (id, name) = (vehicle_id(), speed());
    let retrieve = RetrieveAttribute::builder().id(&id).name(&name).build();
    let speed = || {
        AttributeDocument::<Attribute<Output>>::parse(
            r#"{"type":"Property","value":80,"unitCode":"KMH","createdAt":"2024-05-01T10:00:00Z","modifiedAt":"2024-05-01T10:05:00Z"}"#,
            Lossless::Normalized,
        )
        .unwrap()
    };
    assert_retrievals_read_back(&retrieve, speed);
}

#[test]
fn retrieve_attribute_value_reads_back_the_value() {
    let (id, name) = (vehicle_id(), "address".parse::<AttributeName>().unwrap());
    let retrieve = RetrieveAttributeValue::builder().id(&id).name(&name).build();
    assert_retrievals_read_back(&retrieve, || r#"{"street":"Grote Markt","city":"Brussels"}"#.parse::<RawJson>().unwrap());
}

/// The answer of a creation of an entity map, with `status`.
fn map_created(status: ResultStatus) -> Retrieved<EntityMap> {
    Retrieved::builder()
        .body(returned_entity_map())
        .status(status)
        .entity_map(entity_map_location())
        .build()
}

#[test]
fn create_entity_map_reads_back_the_map_created_by_a_get_and_by_a_post() {
    let vehicles = vehicles();
    let get = CreateEntityMap::builder().entity_type(&vehicles).build();
    assert_reads_back(&get, &map_created(ResultStatus::Created));
    assert_reads_back(&get, &map_created(ResultStatus::NonAuthoritativeInformation));
    let post = CreateEntityMap::builder().entity_type(&vehicles).method(QueryMethod::Post).build();
    assert_reads_back(&post, &map_created(ResultStatus::Created));
}

#[test]
fn create_temporal_entity_map_reads_back_the_map_created() {
    let (vehicles, window) = (vehicles(), window());
    let create = CreateTemporalEntityMap::builder().entity_type(&vehicles).temporal_q(&window).build();
    assert_reads_back(&create, &map_created(ResultStatus::Created));
}
