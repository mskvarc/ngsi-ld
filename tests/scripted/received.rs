use crate::fixtures::{endpoint, vehicle, vehicle_id};
use http::{Method, StatusCode};
use ngsi_ld::{
    http::{
        BatchOutcome,
        operation::{CreateEntity, DeleteEntity, Operation},
    },
    scripted::{Answer, Calls, Expectation, Script},
};
use pretty_assertions::assert_eq;

#[test]
fn a_script_that_answered_nothing_has_received_nothing() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Done)).calls(Calls::Any))
        .build()
        .unwrap();
    assert!(script.received().is_empty());
}

#[test]
fn every_request_answered_matched_or_not_is_kept_as_received_in_the_order_received() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let vehicle = vehicle();
    let create = CreateEntity::builder().entity(&vehicle).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Done)))
        .build()
        .unwrap();
    let deleting = delete.to_request(&endpoint()).unwrap();
    let creating = create.to_request(&endpoint()).unwrap();
    assert_eq!(script.respond(&deleting).status(), StatusCode::NO_CONTENT);
    assert_eq!(script.respond(&creating).status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(script.respond(&deleting).status(), StatusCode::NO_CONTENT);

    let received = script.received();
    let seen: Vec<(&Method, String)> = received.iter().map(|request| (request.method(), request.uri().to_string())).collect();
    assert_eq!(
        seen,
        [
            (&Method::DELETE, "http://broker.test/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567".to_owned()),
            (&Method::POST, "http://broker.test/ngsi-ld/v1/entities".to_owned()),
            (&Method::DELETE, "http://broker.test/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567".to_owned()),
        ]
    );
    assert_eq!(received[1].headers(), creating.headers());
    assert_eq!(received[1].body(), creating.body());
    assert_eq!(script.verify().unwrap_err().requests().len(), 1);
}
