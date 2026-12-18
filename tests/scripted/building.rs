use crate::{
    documents::{
        simplified_vehicle,
        simplified_vehicle_feature,
        user_context,
        vehicle_feature,
        vehicle_feature_with_context_in_properties,
        vehicle_feature_with_own_context,
    },
    fixtures::{covered, endpoint, fast_vehicles, location, returned_vehicle, speed, vehicle, vehicle_id, vehicles},
};
use http::{StatusCode, header::LOCATION};
use indexmap::IndexMap;
use ngsi_ld::{
    http::{
        CreateOutcome,
        Page,
        RequestError,
        ResponseError,
        ResultStatus,
        Retrieved,
        operation::{CreateEntity, GeoJson, QueryEntities, RetrieveEntity, Simplified},
    },
    model::{DatasetId, Feature, Lossless, SimplifiedEntity, SimplifiedValue, Value},
    scripted::{Answer, Expectation, Script, ScriptError},
};

/// The id of the first vehicle of a page.
const A: &str = "urn:ngsi-ld:Vehicle:A4567";
/// The id of the second vehicle of a page.
const B: &str = "urn:ngsi-ld:Vehicle:B9211";

#[test]
fn an_expectation_whose_request_cannot_be_built_is_refused() {
    let vehicles = vehicles();
    // `limit=0` asks for the count alone, so it needs `count` (clause 6.3.13).
    let query = QueryEntities::builder().entity_type(&vehicles).limit(0).format(Lossless::Normalized).build();
    let error = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&query).answer(Answer::outcome(fast_vehicles(2))))
        .build()
        .unwrap_err();
    assert!(
        matches!(
            error,
            ScriptError::Request {
                index: 0,
                source: RequestError::Argument(_)
            }
        ),
        "{error:?}"
    );
}

#[test]
fn a_page_with_a_status_query_entities_does_not_define_is_refused() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let partial = Page::builder()
        .items(fast_vehicles(2).into_items())
        .status(ResultStatus::PartialContent(covered()))
        .build();
    let error = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&query).answer(Answer::outcome(partial)))
        .build()
        .unwrap_err();
    assert!(
        matches!(
            error,
            ScriptError::Status {
                index: 0,
                status: StatusCode::PARTIAL_CONTENT
            }
        ),
        "{error:?}"
    );
}

#[test]
fn a_retrieval_with_a_status_retrieve_entity_does_not_define_is_refused() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let created = Retrieved::builder()
        .body(returned_vehicle(id.as_str(), 80))
        .status(ResultStatus::Created)
        .build();
    let error = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&retrieve).answer(Answer::outcome(created)))
        .build()
        .unwrap_err();
    assert!(
        matches!(
            error,
            ScriptError::Status {
                index: 0,
                status: StatusCode::CREATED
            }
        ),
        "{error:?}"
    );
}

#[test]
fn a_created_entity_whose_location_holds_characters_outside_ascii_is_refused() {
    let vehicle = vehicle();
    let create = CreateEntity::builder().entity(&vehicle).build();
    let created = |path: &str| CreateOutcome::Created { location: location(path) };
    let error = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&create).answer(Answer::outcome(created("/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567"))))
        .expectation(Expectation::of(&create).answer(Answer::outcome(created("/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:Caf\u{e9}"))))
        .build()
        .unwrap_err();
    assert!(matches!(&error, ScriptError::Header { index: 1, name } if *name == LOCATION), "{error:?}");
    assert_eq!(error.to_string(), "the answer of expectation 1 cannot carry its location header");
}

/// The simplified vehicle `id` whose speed is a `dataset` holding another `dataset`.
fn simplified_vehicle_with_nested_dataset(id: &str) -> SimplifiedEntity {
    let instances = IndexMap::from([(DatasetId::DefaultInstance, SimplifiedValue::Value(Value::from(80)))]);
    let nested = IndexMap::from([(DatasetId::DefaultInstance, SimplifiedValue::Dataset(instances))]);
    let mut vehicle = simplified_vehicle(id, 80);
    vehicle.attributes.insert(speed(), SimplifiedValue::Dataset(nested));
    vehicle
}

#[test]
fn a_simplified_entity_holding_a_dataset_within_a_dataset_is_refused() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Simplified).build();
    let vehicle = simplified_vehicle_with_nested_dataset(id.as_str());
    let error = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&retrieve).answer(Answer::outcome(Retrieved::builder().body(vehicle).build())))
        .build()
        .unwrap_err();
    assert!(
        matches!(
            &error,
            ScriptError::Unreadable { index: 0, source } if matches!(**source, ResponseError::Body { status: StatusCode::OK, .. })
        ),
        "{error:?}"
    );
}

#[test]
fn a_page_of_features_one_of_which_carries_its_own_context_is_refused() {
    let (id, vehicles) = (vehicle_id(), vehicles());
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let query = QueryEntities::builder()
        .entity_type(&vehicles)
        .format(GeoJson {
            form: Lossless::Normalized,
            geometry_property: None,
        })
        .build();
    for carrying in [vehicle_feature_with_own_context, vehicle_feature_with_context_in_properties] {
        let page = Page::builder().items([vehicle_feature(A, 80), carrying(B, 95)]).context(user_context()).build();
        let error = Script::builder()
            .endpoint(endpoint())
            .expectation(Expectation::of(&retrieve).answer(Answer::outcome(Retrieved::builder().body(returned_vehicle(A, 80)).build())))
            .expectation(Expectation::of(&query).answer(Answer::outcome(page)))
            .build()
            .unwrap_err();
        assert!(matches!(error, ScriptError::FeatureContext { index: 1 }), "{error:?}");
        assert_eq!(
            error.to_string(),
            "the page answered by expectation 1 holds a Feature carrying its own @context"
        );
    }
}

/// The simplified vehicle `id` as a Feature carrying the `@context` of the user beside its other members.
fn simplified_feature_with_own_context(id: &str) -> Feature<SimplifiedEntity> {
    let mut feature = simplified_vehicle_feature(id, 95);
    feature.context = Some(user_context());
    feature
}

/// The simplified vehicle `id` as a Feature carrying the `@context` of the user in its `properties`.
fn simplified_feature_with_context_in_properties(id: &str) -> Feature<SimplifiedEntity> {
    let mut feature = simplified_vehicle_feature(id, 95);
    feature.entity.context = Some(user_context());
    feature
}

#[test]
fn a_page_of_simplified_features_one_of_which_carries_its_own_context_is_refused() {
    let vehicles = vehicles();
    let query = QueryEntities::builder()
        .entity_type(&vehicles)
        .format(GeoJson {
            form: Simplified,
            geometry_property: None,
        })
        .build();
    for carrying in [simplified_feature_with_own_context, simplified_feature_with_context_in_properties] {
        let page = Page::builder().items([carrying(A), simplified_vehicle_feature(B, 80)]).build();
        let error = Script::builder()
            .endpoint(endpoint())
            .expectation(Expectation::of(&query).answer(Answer::outcome(page)))
            .build()
            .unwrap_err();
        assert!(matches!(error, ScriptError::FeatureContext { index: 0 }), "{error:?}");
    }
}
