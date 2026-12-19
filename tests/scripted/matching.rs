use crate::fixtures::{endpoint, fast_vehicles, query, returned_vehicle, speed, vehicle_id, vehicles};
use bytes::Bytes;
use headers::HeaderMapExt;
use http::{
    HeaderValue,
    Method,
    Request,
    StatusCode,
    Uri,
    header::{CONTENT_TYPE, LINK},
};
use iri_rs::IriRefBuf;
use ngsi_ld::{
    http::{
        ApiEndpoint,
        Page,
        ResponseContext,
        ResponseError,
        Retrieved,
        UpdateOutcome,
        headers::{Link, NgsiLdEntityMap},
        operation::{AppendAttributes, EntityMapRequest, OnSnapshot, Operation, QueryEntities, RetrieveEntity},
    },
    model::{AttributeName, CORE_CONTEXT, Context, EntityFragment, ErrorType, Lossless, Tenant},
    scripted::{Answer, Calls, Expectation, Script, Strictness},
    snapshot::SnapshotId,
};
use pretty_assertions::assert_eq;

/// A script on `endpoint` whose only expectation is the Query Entities `type=Vehicle&q=speed>50`, matched as closely
/// as `strictness` asks.
fn fast_vehicles_script(endpoint: ApiEndpoint, strictness: Strictness) -> Script {
    let (vehicles, fast) = (vehicles(), query("speed>50"));
    let expected = QueryEntities::builder().entity_type(&vehicles).q(&fast).format(Lossless::Normalized).build();
    Script::builder()
        .endpoint(endpoint)
        .expectation(
            Expectation::of(&expected)
                .answer(Answer::outcome(fast_vehicles(2)))
                .calls(Calls::Any)
                .strictness(strictness),
        )
        .build()
        .unwrap()
}

/// The request a client sends for the Query Entities `type=Vehicle&q=speed>50`, with `query_string` as its query
/// string.
fn fast_vehicles_query(query_string: &str) -> Request<Bytes> {
    let (vehicles, fast) = (vehicles(), query("speed>50"));
    let request = QueryEntities::builder()
        .entity_type(&vehicles)
        .q(&fast)
        .format(Lossless::Normalized)
        .build()
        .to_request(&endpoint())
        .unwrap();
    at(request, &format!("http://broker.test/ngsi-ld/v1/entities?{query_string}"))
}

/// `request` sent to `uri` instead.
fn at(mut request: Request<Bytes>, uri: &str) -> Request<Bytes> {
    *request.uri_mut() = uri.parse::<Uri>().unwrap();
    request
}

/// Whether `script` answers `request` with one of its expectations: a request no expectation matches is answered with
/// an `OperationNotSupported` problem, and the expectations of these tests answer with a success.
fn is_answered(script: &Script, request: &Request<Bytes>) -> bool {
    script.respond(request).status().is_success()
}

/// Asserts that `script` answers `request` with an `OperationNotSupported` problem and reports it as the last request
/// no expectation matched.
fn assert_unmatched(script: &Script, request: &Request<Bytes>) {
    let response = script.respond(request);
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let unmet = script.verify().unwrap_err();
    let unmatched = unmet.requests().last().unwrap();
    assert_eq!((unmatched.method(), unmatched.uri()), (request.method(), request.uri()));
}

#[test]
fn a_partial_expectation_matches_a_request_with_an_extra_parameter() {
    let (vehicles, fast) = (vehicles(), query("speed>50"));
    let expected = QueryEntities::builder().entity_type(&vehicles).q(&fast).format(Lossless::Normalized).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&expected).answer(Answer::outcome(fast_vehicles(2))))
        .build()
        .unwrap();
    let received = QueryEntities::builder()
        .entity_type(&vehicles)
        .q(&fast)
        .limit(10)
        .format(Lossless::Normalized)
        .build();
    let request = received.to_request(&endpoint()).unwrap();
    assert_eq!(request.uri(), "http://broker.test/ngsi-ld/v1/entities?type=Vehicle&q=speed%3E50&limit=10");
    let page = received.decode(&ResponseContext::new(&request), script.respond(&request)).unwrap();
    assert_eq!(page.items(), fast_vehicles(2).items());
    assert_eq!(page.total(), Some(2));
    script.verify().unwrap();
}

#[test]
fn an_unmatched_request_is_answered_with_operation_not_supported_and_reported() {
    let (vehicles, fast, faster) = (vehicles(), query("speed>50"), query("speed>60"));
    let expected = QueryEntities::builder().entity_type(&vehicles).q(&fast).format(Lossless::Normalized).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&expected).answer(Answer::outcome(fast_vehicles(2))))
        .build()
        .unwrap();
    let received = QueryEntities::builder().entity_type(&vehicles).q(&faster).format(Lossless::Normalized).build();
    let request = received.to_request(&endpoint()).unwrap();
    let Err(ResponseError::Problem { status, details, .. }) = received.decode(&ResponseContext::new(&request), script.respond(&request)) else {
        panic!("an OperationNotSupported problem");
    };
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(details.error_type, Some(ErrorType::OperationNotSupported));
    let unmet = script.verify().unwrap_err();
    let [unmatched] = unmet.requests() else { panic!("one unmatched request") };
    assert_eq!(unmatched.method(), "GET");
    assert_eq!(unmatched.uri(), "http://broker.test/ngsi-ld/v1/entities?type=Vehicle&q=speed%3E60");
    let [never_called] = unmet.expectations() else {
        panic!("one unmet expectation")
    };
    assert_eq!(never_called.index(), 0);
    assert_eq!(never_called.received(), 0);
}

#[test]
fn an_exact_expectation_does_not_match_a_request_with_an_extra_parameter() {
    let script = fast_vehicles_script(endpoint(), Strictness::Exact);
    assert!(is_answered(&script, &fast_vehicles_query("type=Vehicle&q=speed%3E50")));
    assert_unmatched(&script, &fast_vehicles_query("type=Vehicle&q=speed%3E50&limit=10"));
}

#[test]
fn a_query_is_matched_by_another_spelling_that_prints_the_same() {
    let script = fast_vehicles_script(endpoint(), Strictness::Exact);
    assert!(is_answered(&script, &fast_vehicles_query("type=Vehicle&q=(speed%3E50)")));
    script.verify().unwrap();
}

#[test]
fn a_list_without_order_is_matched_in_another_order() {
    let (vehicles, names) = (vehicles(), ["brandName".parse::<AttributeName>().unwrap(), speed()]);
    let expected = QueryEntities::builder()
        .entity_type(&vehicles)
        .attrs(&names)
        .format(Lossless::Normalized)
        .build();
    let request = expected.to_request(&endpoint()).unwrap();
    assert_eq!(request.uri(), "http://broker.test/ngsi-ld/v1/entities?type=Vehicle&attrs=brandName,speed");
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(
            Expectation::of(&expected)
                .answer(Answer::outcome(Page::builder().items([]).build()))
                .strictness(Strictness::Exact),
        )
        .build()
        .unwrap();
    assert!(is_answered(
        &script,
        &at(request, "http://broker.test/ngsi-ld/v1/entities?type=Vehicle&attrs=speed,brandName")
    ));
    script.verify().unwrap();
}

#[test]
fn a_value_is_matched_by_every_percent_encoding_of_it() {
    let script = fast_vehicles_script(endpoint(), Strictness::Exact);
    for spelling in [
        "type=Vehicle&q=speed%3E50",
        "type=Vehicle&q=speed%3e50",
        "type=Vehicle&q=%73peed%3E50",
        "%74ype=Vehicle&q=speed%3E50",
    ] {
        assert!(is_answered(&script, &fast_vehicles_query(spelling)), "{spelling}");
    }
    script.verify().unwrap();
}

#[test]
fn an_entity_id_in_the_path_is_matched_encoded_or_not() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(
            Expectation::of(&retrieve)
                .answer(Answer::outcome(Retrieved::builder().body(returned_vehicle(id.as_str(), 80)).build()))
                .calls(Calls::Exactly(2)),
        )
        .build()
        .unwrap();
    let raw = at(
        retrieve.to_request(&endpoint()).unwrap(),
        "http://broker.test/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567",
    );
    let encoded = at(
        retrieve.to_request(&endpoint()).unwrap(),
        "http://broker.test/ngsi-ld/v1/entities/urn%3Angsi-ld%3AVehicle%3AA4567",
    );
    assert!(is_answered(&script, &raw));
    assert!(is_answered(&script, &encoded));
    script.verify().unwrap();
}

#[test]
fn another_method_on_the_same_path_is_unmatched() {
    let script = fast_vehicles_script(endpoint(), Strictness::Partial);
    let mut post = fast_vehicles_query("type=Vehicle&q=speed%3E50");
    *post.method_mut() = Method::POST;
    assert_unmatched(&script, &post);
}

#[test]
fn a_tenanted_endpoint_matches_only_requests_to_its_tenant() {
    let (t1, t2) = ("t1".parse::<Tenant>().unwrap(), "t2".parse::<Tenant>().unwrap());
    // The script owns the endpoint of its tenant, and the requests are built against the same tenant.
    let script = fast_vehicles_script(endpoint().with_tenant(t1.clone()), Strictness::Partial);
    let (vehicles, fast) = (vehicles(), query("speed>50"));
    let received = QueryEntities::builder().entity_type(&vehicles).q(&fast).format(Lossless::Normalized).build();
    assert_unmatched(&script, &received.to_request(&endpoint().with_tenant(t2)).unwrap());
    assert_unmatched(&script, &received.to_request(&endpoint()).unwrap());
    assert!(is_answered(&script, &received.to_request(&endpoint().with_tenant(t1)).unwrap()));
}

#[test]
fn an_expectation_on_a_snapshot_matches_only_requests_on_that_snapshot() {
    let (vehicles, fast) = (vehicles(), query("speed>50"));
    let (aimed, other) = (
        "urn:ngsi-ld:Snapshot:1".parse::<SnapshotId>().unwrap(),
        "urn:ngsi-ld:Snapshot:2".parse::<SnapshotId>().unwrap(),
    );
    let query = QueryEntities::builder().entity_type(&vehicles).q(&fast).format(Lossless::Normalized).build();
    for strictness in [Strictness::Partial, Strictness::Exact] {
        let script = Script::builder()
            .endpoint(endpoint())
            .expectation(
                Expectation::of(&OnSnapshot::new(&aimed, &query))
                    .answer(Answer::outcome(fast_vehicles(2)))
                    .calls(Calls::Any)
                    .strictness(strictness),
            )
            .build()
            .unwrap();
        assert_unmatched(&script, &query.to_request(&endpoint()).unwrap());
        assert_unmatched(&script, &OnSnapshot::new(&other, &query).to_request(&endpoint()).unwrap());
        assert!(is_answered(&script, &OnSnapshot::new(&aimed, &query).to_request(&endpoint()).unwrap()));
    }
}

#[test]
fn an_expectation_on_no_snapshot_matches_a_request_on_one_only_partially() {
    let (vehicles, fast) = (vehicles(), query("speed>50"));
    let snapshot = "urn:ngsi-ld:Snapshot:1".parse::<SnapshotId>().unwrap();
    let query = QueryEntities::builder().entity_type(&vehicles).q(&fast).format(Lossless::Normalized).build();
    let on_snapshot = OnSnapshot::new(&snapshot, &query).to_request(&endpoint()).unwrap();
    let partial = fast_vehicles_script(endpoint(), Strictness::Partial);
    assert!(is_answered(&partial, &on_snapshot));
    partial.verify().unwrap();
    assert_unmatched(&fast_vehicles_script(endpoint(), Strictness::Exact), &on_snapshot);
}

/// The request to use the entity map at `/ngsi-ld/v1/entityMaps/{id}`.
fn reuse(id: &str) -> EntityMapRequest {
    let location = IriRefBuf::new(format!("/ngsi-ld/v1/entityMaps/{id}")).unwrap();
    EntityMapRequest::reuse(NgsiLdEntityMap::try_new(location).unwrap())
}

#[test]
fn an_expectation_reusing_an_entity_map_matches_only_requests_naming_that_map() {
    let vehicles = vehicles();
    let (named, other) = (reuse("urn:ngsi-ld:EntityMap:1"), reuse("urn:ngsi-ld:EntityMap:2"));
    let expected = QueryEntities::builder()
        .entity_type(&vehicles)
        .entity_map(&named)
        .format(Lossless::Normalized)
        .build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(
            Expectation::of(&expected)
                .answer(Answer::outcome(Page::builder().items([]).build()))
                .calls(Calls::Any),
        )
        .build()
        .unwrap();
    let without_map = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    assert_unmatched(&script, &without_map.to_request(&endpoint()).unwrap());
    let other_map = QueryEntities::builder()
        .entity_type(&vehicles)
        .entity_map(&other)
        .format(Lossless::Normalized)
        .build();
    assert_unmatched(&script, &other_map.to_request(&endpoint()).unwrap());
    assert!(is_answered(&script, &expected.to_request(&endpoint()).unwrap()));
}

/// The endpoint the scripts answer as, on the default tenant, naming the `@context` at `url`.
fn endpoint_in(url: &str) -> ApiEndpoint {
    endpoint().with_context(Context::from(IriRefBuf::new(url.to_owned()).unwrap())).unwrap()
}

#[test]
fn a_request_in_another_context_is_unmatched_at_every_strictness() {
    let (vehicles, fast) = (vehicles(), query("speed>50"));
    let received = QueryEntities::builder().entity_type(&vehicles).q(&fast).format(Lossless::Normalized).build();
    for strictness in [Strictness::Partial, Strictness::Exact] {
        let script = fast_vehicles_script(endpoint_in("https://example.org/fleet.jsonld"), strictness);
        assert_unmatched(&script, &received.to_request(&endpoint_in("https://example.org/parking.jsonld")).unwrap());
        assert_unmatched(&script, &received.to_request(&endpoint()).unwrap());
        assert!(is_answered(
            &script,
            &received.to_request(&endpoint_in("https://example.org/fleet.jsonld")).unwrap()
        ));
    }
}

#[test]
fn a_request_naming_the_core_context_matches_an_expectation_naming_none() {
    let script = fast_vehicles_script(endpoint(), Strictness::Exact);
    let mut request = fast_vehicles_query("type=Vehicle&q=speed%3E50");
    assert!(!request.headers().contains_key(LINK));
    let core = IriRefBuf::new(CORE_CONTEXT.as_str().to_owned()).unwrap();
    request.headers_mut().typed_insert(Link::try_json_ld_context(core).unwrap());
    assert!(is_answered(&script, &request));
    script.verify().unwrap();
}

#[test]
fn an_exact_expectation_matches_a_get_carrying_a_content_type_it_lacks() {
    let script = fast_vehicles_script(endpoint(), Strictness::Exact);
    let mut request = fast_vehicles_query("type=Vehicle&q=speed%3E50");
    assert!(!request.headers().contains_key(CONTENT_TYPE));
    request.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    assert!(is_answered(&script, &request));
    script.verify().unwrap();
}

/// A script whose only expectation is the Append Attributes of `speed` to the vehicle, matched as closely as
/// `strictness` asks.
fn append_speed_script(strictness: Strictness) -> Script {
    let (id, speed) = (vehicle_id(), EntityFragment::builder().property("speed", 0).build().unwrap());
    let append = AppendAttributes::builder().id(&id).fragment(&speed).build();
    Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&append).answer(Answer::outcome(UpdateOutcome::Done)).strictness(strictness))
        .build()
        .unwrap()
}

/// The request of the Append Attributes of `speed` to the vehicle.
fn append_speed() -> Request<Bytes> {
    let (id, speed) = (vehicle_id(), EntityFragment::builder().property("speed", 0).build().unwrap());
    AppendAttributes::builder().id(&id).fragment(&speed).build().to_request(&endpoint()).unwrap()
}

#[test]
fn a_post_whose_content_type_differs_from_the_expected_one_is_unmatched_at_every_strictness() {
    for strictness in [Strictness::Partial, Strictness::Exact] {
        let script = append_speed_script(strictness);
        assert!(is_answered(&script, &append_speed()));
        let mut other_type = append_speed();
        assert_eq!(other_type.headers()[CONTENT_TYPE], "application/json");
        other_type.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static("application/ld+json"));
        assert_unmatched(&script, &other_type);
    }
}

/// The request of the Append Attributes of `speed` and `brandName` to the vehicle.
fn append_speed_and_brand() -> Request<Bytes> {
    let id = vehicle_id();
    let fragment = EntityFragment::builder()
        .property("speed", 0)
        .property("brandName", "Mercedes")
        .build()
        .unwrap();
    AppendAttributes::builder().id(&id).fragment(&fragment).build().to_request(&endpoint()).unwrap()
}

#[test]
fn a_body_holding_more_than_the_expected_body_is_matched_only_partially() {
    let partial = append_speed_script(Strictness::Partial);
    assert!(is_answered(&partial, &append_speed_and_brand()));
    partial.verify().unwrap();
    assert_unmatched(&append_speed_script(Strictness::Exact), &append_speed_and_brand());
}

#[test]
fn a_body_that_is_not_json_is_unmatched() {
    let script = append_speed_script(Strictness::Partial);
    let mut garbled = append_speed_and_brand();
    *garbled.body_mut() = Bytes::from_static(b"speed is 0");
    assert_unmatched(&script, &garbled);
}

#[test]
fn a_query_that_does_not_parse_is_compared_as_written_and_unmatched() {
    let script = fast_vehicles_script(endpoint(), Strictness::Partial);
    assert_unmatched(&script, &fast_vehicles_query("type=Vehicle&q=speed%3E%3E"));
}
