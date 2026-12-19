use crate::fixtures::{endpoint, fast_vehicles, subscription_id, vehicles};
use bytes::Bytes;
use http::{HeaderValue, Request, header::CONTENT_LENGTH};
use ngsi_ld::{
    http::operation::{Operation, QueryEntities, QueryMethod, UpdateSubscription},
    model::{
        Lossless,
        geometry::{Position, Shape},
    },
    query::geoquery,
    scripted::{Answer, Expectation, Script, Strictness},
    subscription::SubscriptionFragment,
};
use std::str;

/// `request` carrying `body` instead of its own.
fn with_body(request: Request<Bytes>, body: &str) -> Request<Bytes> {
    let (mut parts, _) = request.into_parts();
    parts.headers.insert(CONTENT_LENGTH, HeaderValue::from(body.len()));
    Request::from_parts(parts, Bytes::copy_from_slice(body.as_bytes()))
}

/// Whether `script` answers `request` with its expectation: a request no expectation matches is answered with an
/// `OperationNotSupported` problem, and the expectations of these tests answer with a success.
fn is_answered(script: &Script, request: &Request<Bytes>) -> bool {
    script.respond(request).status().is_success()
}

/// A script whose only expectation is the update `update`, matched as closely as `strictness` asks.
fn update_script(update: &UpdateSubscription<'_>, strictness: Strictness) -> Script {
    Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(update).answer(Answer::outcome(())).strictness(strictness))
        .build()
        .unwrap()
}

#[test]
fn an_update_that_leaves_out_the_id_and_type_its_binding_implies_is_matched() {
    let id = subscription_id();
    let fragment = SubscriptionFragment::builder().description("narrowed").build().unwrap();
    let update = UpdateSubscription::builder().id(&id).fragment(&fragment).build();
    let left_out = with_body(update.to_request(&endpoint()).unwrap(), r#"{"description":"narrowed"}"#);
    for strictness in [Strictness::Partial, Strictness::Exact] {
        assert!(is_answered(&update_script(&update, strictness), &left_out), "{strictness:?}");
    }
}

#[test]
fn an_update_that_names_another_subscription_in_its_body_is_unmatched() {
    let id = subscription_id();
    let fragment = SubscriptionFragment::builder().description("narrowed").build().unwrap();
    let update = UpdateSubscription::builder().id(&id).fragment(&fragment).build();
    let another = with_body(
        update.to_request(&endpoint()).unwrap(),
        r#"{"id":"urn:ngsi-ld:Subscription:2","description":"narrowed"}"#,
    );
    assert!(!is_answered(&update_script(&update, Strictness::Partial), &another));
}

#[test]
fn a_posted_query_whose_geoquery_coordinates_are_a_string_is_matched_exactly() {
    let vehicles = vehicles();
    let near = geoquery::near_max(2000, Shape::Point(Position::try_new(8.0, 40.0).unwrap())).build().unwrap();
    let query = QueryEntities::builder()
        .entity_type(&vehicles)
        .geo_q(&near)
        .method(QueryMethod::Post)
        .format(Lossless::Normalized)
        .build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&query).answer(Answer::outcome(fast_vehicles(2))).strictness(Strictness::Exact))
        .build()
        .unwrap();
    let written = query.to_request(&endpoint()).unwrap();
    let text = str::from_utf8(written.body()).unwrap().to_owned();
    assert!(text.contains(r#""coordinates":[8,40]"#), "{text}");
    let as_string = with_body(written, &text.replace(r#""coordinates":[8,40]"#, r#""coordinates":"[8,40]""#));
    assert!(is_answered(&script, &as_string));
}
