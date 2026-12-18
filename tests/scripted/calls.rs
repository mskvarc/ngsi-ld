use crate::fixtures::{endpoint, refused, vehicle_id};
use bytes::Bytes;
use http::{Method, Request, StatusCode};
use ngsi_ld::{
    http::{
        BatchOutcome,
        ResponseContext,
        operation::{DeleteEntity, Operation},
    },
    scripted::{Answer, Calls, Expectation, Script, Unmatched},
};
use pretty_assertions::assert_eq;
use std::{
    sync::Barrier,
    thread,
    time::{Duration, Instant},
};

/// What `delete` reads from the answer `script` gives its request.
fn delete_answered(script: &Script, delete: &DeleteEntity<'_>) -> BatchOutcome {
    let request = delete.to_request(&endpoint()).unwrap();
    delete.decode(&ResponseContext::new(&request), script.respond(&request)).unwrap()
}

/// The request of the deletion of the vehicle.
fn delete_request() -> Request<Bytes> {
    let id = vehicle_id();
    DeleteEntity::builder().id(&id).build().to_request(&endpoint()).unwrap()
}

#[test]
fn answers_are_given_in_turn_and_the_last_one_repeats() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(
            Expectation::of(&delete)
                .answer(Answer::outcome(BatchOutcome::Done))
                .then(Answer::outcome(BatchOutcome::Partial(refused()))),
        )
        .build()
        .unwrap();
    let outcomes: Vec<BatchOutcome> = (0..3).map(|_| delete_answered(&script, &delete)).collect();
    assert_eq!(
        outcomes,
        [BatchOutcome::Done, BatchOutcome::Partial(refused()), BatchOutcome::Partial(refused())]
    );
    script.verify().unwrap();
}

#[test]
fn a_request_past_an_exact_count_falls_through_to_the_next_matching_expectation() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Done)).calls(Calls::Exactly(1)))
        .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Partial(refused()))))
        .build()
        .unwrap();
    assert_eq!(delete_answered(&script, &delete), BatchOutcome::Done);
    assert_eq!(delete_answered(&script, &delete), BatchOutcome::Partial(refused()));
    assert_eq!(delete_answered(&script, &delete), BatchOutcome::Partial(refused()));
    script.verify().unwrap();
}

#[test]
fn a_request_past_an_exact_count_with_no_other_expectation_is_unmatched() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Done)).calls(Calls::Exactly(1)))
        .build()
        .unwrap();
    assert_eq!(script.respond(&delete_request()).status(), StatusCode::NO_CONTENT);
    assert_eq!(script.respond(&delete_request()).status(), StatusCode::UNPROCESSABLE_ENTITY);
    let unmet = script.verify().unwrap_err();
    assert_eq!(unmet.expectations().len(), 0);
    assert_eq!(unmet.requests().len(), 1);
}

#[test]
fn a_delayed_answer_is_given_at_once_without_a_server() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Done).delayed(Duration::from_secs(60))))
        .build()
        .unwrap();
    let started = Instant::now();
    assert_eq!(delete_answered(&script, &delete), BatchOutcome::Done);
    assert!(started.elapsed() < Duration::from_secs(30), "{:?}", started.elapsed());
    script.verify().unwrap();
}

#[test]
fn of_two_expectations_a_request_matches_the_first_declared_answers() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Done)))
        .expectation(
            Expectation::of(&delete)
                .answer(Answer::outcome(BatchOutcome::Partial(refused())))
                .calls(Calls::Any),
        )
        .build()
        .unwrap();
    for _ in 0..2 {
        assert_eq!(delete_answered(&script, &delete), BatchOutcome::Done);
    }
    script.verify().unwrap();
}

#[test]
fn an_expectation_asking_for_at_least_one_call_is_unmet_until_called() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Done)))
        .build()
        .unwrap();
    let unmet = script.verify().unwrap_err();
    let [never_called] = unmet.expectations() else {
        panic!("one unmet expectation, got {unmet:?}")
    };
    assert_eq!(never_called.index(), 0);
    assert_eq!(never_called.method(), Method::DELETE);
    assert_eq!(never_called.uri(), "http://broker.test/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567");
    assert_eq!(never_called.calls(), Calls::AtLeastOnce);
    assert_eq!(never_called.received(), 0);
    assert_eq!(unmet.requests().len(), 0);
    assert_eq!(delete_answered(&script, &delete), BatchOutcome::Done);
    script.verify().unwrap();
}

#[test]
fn an_unmatched_request_is_reported_with_its_method_and_uri() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Done)).calls(Calls::Any))
        .build()
        .unwrap();
    let other = Request::get("http://broker.test/ngsi-ld/v1/types").body(Bytes::new()).unwrap();
    assert_eq!(script.respond(&other).status(), StatusCode::UNPROCESSABLE_ENTITY);
    let unmet = script.verify().unwrap_err();
    assert_eq!(unmet.expectations().len(), 0);
    let [unmatched] = unmet.requests() else {
        panic!("one unmatched request, got {unmet:?}")
    };
    assert_eq!(unmatched.method(), Method::GET);
    assert_eq!(unmatched.uri(), "http://broker.test/ngsi-ld/v1/types");
}

#[test]
fn a_script_tolerating_unmatched_requests_answers_and_keeps_them_without_reporting_them() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .unmatched(Unmatched::Tolerated)
        .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Done)))
        .build()
        .unwrap();
    let other = Request::get("http://broker.test/ngsi-ld/v1/types").body(Bytes::new()).unwrap();
    assert_eq!(script.respond(&other).status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(delete_answered(&script, &delete), BatchOutcome::Done);
    assert_eq!(script.received().len(), 2);
    script.verify().unwrap();
}

#[test]
fn a_script_tolerating_unmatched_requests_still_reports_an_unmet_expectation() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .unmatched(Unmatched::Tolerated)
        .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Done)))
        .build()
        .unwrap();
    let other = Request::get("http://broker.test/ngsi-ld/v1/types").body(Bytes::new()).unwrap();
    assert_eq!(script.respond(&other).status(), StatusCode::UNPROCESSABLE_ENTITY);
    let unmet = script.verify().unwrap_err();
    assert_eq!(unmet.expectations().len(), 1);
    assert_eq!(unmet.requests().len(), 0);
}

#[test]
fn an_expectation_answering_any_number_of_calls_is_met_when_never_called() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Done)).calls(Calls::Any))
        .build()
        .unwrap();
    script.verify().unwrap();
}

#[test]
fn concurrent_requests_each_take_a_call_of_an_exact_count() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&delete).answer(Answer::outcome(BatchOutcome::Done)).calls(Calls::Exactly(64)))
        .build()
        .unwrap();
    // Every thread waits for the others, so the 64 requests reach the script together.
    let start = Barrier::new(64);
    let statuses: Vec<StatusCode> = thread::scope(|scope| {
        let threads: Vec<_> = (0..64)
            .map(|_| {
                scope.spawn(|| {
                    let request = delete_request();
                    start.wait();
                    script.respond(&request).status()
                })
            })
            .collect();
        threads.into_iter().map(|thread| thread.join().unwrap()).collect()
    });
    assert_eq!(statuses, [StatusCode::NO_CONTENT; 64]);
    assert_eq!(script.received().len(), 64);
    script.verify().unwrap();
}
