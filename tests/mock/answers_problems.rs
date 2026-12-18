use crate::{
    answering::answered,
    fixtures::{ROOT, endpoint, fast_vehicles, refused, returned_vehicle, vehicle_id, vehicles},
};
use bytes::Bytes;
use headers::HeaderMapExt;
use http::{HeaderValue, Request, Response, StatusCode, header::LINK};
use iri_rs::IriRefBuf;
use mediatype::MediaTypeBuf;
use ngsi_ld::{
    http::{
        BatchOutcome,
        Endpoint,
        ResponseContext,
        ResponseError,
        Retrieved,
        headers::Link,
        operation::{DeleteEntity, Head, Operation, QueryEntities, RetrieveEntity},
    },
    mock::{Answer, Answerable, Expectation, Script, ScriptError, UncheckedAnswer},
    model::{ErrorType, Lossless, ProblemDetails},
};
use pretty_assertions::assert_eq;
use url::Url;

/// A problem of `error_type`, with `status` as its `status` member.
fn problem(error_type: ErrorType, status: Option<u16>) -> ProblemDetails {
    ProblemDetails::builder()
        .error_type(error_type)
        .title("Refused")
        .detail("urn:ngsi-ld:Vehicle:A4567 cannot be retrieved")
        .maybe_status(status)
        .build()
}

/// The status and the details of the problem a retrieval of the vehicle reads from the answer `details`.
fn problem_read(details: ProblemDetails) -> (StatusCode, ProblemDetails) {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    match answered(&retrieve, Answer::problem(details)) {
        Err(ResponseError::Problem { status, details, .. }) => (status, *details),
        other => panic!("expected a problem, got {other:?}"),
    }
}

#[test]
fn a_problem_of_each_error_type_of_table_6_3_2_1_is_answered_with_its_status_and_read_back_equal() {
    let table = [
        (ErrorType::AlreadyExists, StatusCode::CONFLICT),
        (ErrorType::BadRequestData, StatusCode::BAD_REQUEST),
        (ErrorType::InternalError, StatusCode::INTERNAL_SERVER_ERROR),
        (ErrorType::InvalidRequest, StatusCode::BAD_REQUEST),
        (ErrorType::LdContextNotAvailable, StatusCode::GATEWAY_TIMEOUT),
        (ErrorType::NoMultiTenantSupport, StatusCode::NOT_IMPLEMENTED),
        (ErrorType::NonexistentTenant, StatusCode::NOT_FOUND),
        (ErrorType::OperationNotSupported, StatusCode::UNPROCESSABLE_ENTITY),
        (ErrorType::ResourceNotFound, StatusCode::NOT_FOUND),
        (ErrorType::TooComplexQuery, StatusCode::FORBIDDEN),
        (ErrorType::TooManyResults, StatusCode::FORBIDDEN),
    ];
    for (error_type, status) in table {
        let details = problem(error_type, None);
        // The answer owns its problem, and the comparison keeps the problem scripted.
        assert_eq!(problem_read(details.clone()), (status, details));
    }
}

#[test]
fn a_problem_whose_type_table_6_3_2_1_does_not_map_is_answered_with_its_status_member() {
    let busy: ErrorType = "https://example.org/errors/Busy".parse().unwrap();
    for (error_type, status) in [(ErrorType::Conflict, StatusCode::CONFLICT), (busy, StatusCode::SERVICE_UNAVAILABLE)] {
        let details = problem(error_type, Some(status.as_u16()));
        // The answer owns its problem, and the comparison keeps the problem scripted.
        assert_eq!(problem_read(details.clone()), (status, details));
    }
}

#[test]
fn a_problem_whose_type_table_6_3_2_1_does_not_map_and_without_status_member_is_refused() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let busy: ErrorType = "https://example.org/errors/Busy".parse().unwrap();
    for error_type in [ErrorType::Conflict, busy] {
        // The script owns the problem it refuses, and the comparison keeps its type.
        let error = Script::builder()
            .endpoint(endpoint())
            .expectation(Expectation::of(&retrieve).answer(Answer::problem(problem(error_type.clone(), None))))
            .build()
            .unwrap_err();
        assert!(
            matches!(&error, ScriptError::ProblemStatus { index: 0, error_type: Some(named) } if *named == error_type),
            "{error:?}"
        );
    }
}

#[test]
fn a_problem_whose_type_table_6_3_2_1_does_not_map_takes_only_an_error_status_member() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let error = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&retrieve).answer(Answer::problem(problem(ErrorType::Conflict, Some(200)))))
        .build()
        .unwrap_err();
    assert!(
        matches!(
            &error,
            ScriptError::ProblemStatus {
                index: 0,
                error_type: Some(ErrorType::Conflict)
            }
        ),
        "{error:?}"
    );
    let details = problem(ErrorType::Conflict, Some(409));
    // The answer owns its problem, and the comparison keeps the problem scripted.
    assert_eq!(problem_read(details.clone()), (StatusCode::CONFLICT, details));
}

#[test]
fn a_problem_answering_a_head_request_has_no_body_and_reads_back_as_its_status() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let head = Head::new(&retrieve);
    let error = answered(&head, Answer::problem(problem(ErrorType::ResourceNotFound, None))).unwrap_err();
    assert!(
        matches!(
            error,
            ResponseError::Status {
                status: StatusCode::NOT_FOUND,
                ..
            }
        ),
        "{error:?}"
    );
}

#[test]
fn an_unmatched_head_request_is_answered_without_a_body() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let head = Head::new(&retrieve);
    let script = Script::builder().endpoint(endpoint()).build().unwrap();
    let request = head.to_request(script.endpoint()).unwrap();
    let response = script.respond(&request);
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(response.body().is_empty());
    let error = head.decode(&ResponseContext::new(&request), response).unwrap_err();
    assert!(
        matches!(
            error,
            ResponseError::Status {
                status: StatusCode::UNPROCESSABLE_ENTITY,
                ..
            }
        ),
        "{error:?}"
    );
}

/// The URL of the `@context` of the client.
const CONTEXT: &str = "https://example.org/context.jsonld";

/// The endpoint the scripts answer as, delivering the `@context` of the client in a `Link`.
fn linking_endpoint() -> Endpoint {
    Endpoint::builder()
        .base_url(Url::parse(ROOT).unwrap())
        .context(IriRefBuf::new(CONTEXT.to_owned()).unwrap())
        .build()
        .unwrap()
}

/// The response of a script on the default endpoint whose only expectation is `operation` answered with `answer`, to
/// the request of `operation` built for `sent_to`.
fn response_to<O: Answerable>(operation: &O, answer: Answer<O::Outcome>, sent_to: &Endpoint) -> (Request<Bytes>, Response<Bytes>) {
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(operation).answer(answer))
        .build()
        .unwrap();
    let request = operation.to_request(sent_to).unwrap();
    let response = script.respond(&request);
    script.verify().unwrap();
    (request, response)
}

/// The `Link` lines of a request or a response.
fn link_lines(headers: &http::HeaderMap) -> Vec<&HeaderValue> {
    headers.get_all(LINK).iter().collect()
}

#[test]
fn an_answer_with_a_body_carries_the_link_of_the_request_it_answers() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let answer = Answer::outcome(Retrieved::builder().body(returned_vehicle(id.as_str(), 80)).build());
    let (request, response) = response_to(&retrieve, answer, &linking_endpoint());
    assert_eq!(response.status(), StatusCode::OK);
    assert!(request.headers().contains_key(LINK));
    assert_eq!(link_lines(response.headers()), link_lines(request.headers()));
}

#[test]
fn an_answer_with_a_body_to_a_request_without_link_carries_the_link_to_the_core_context() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let answer = Answer::outcome(Retrieved::builder().body(returned_vehicle(id.as_str(), 80)).build());
    let (request, response) = response_to(&retrieve, answer, &endpoint());
    assert!(!request.headers().contains_key(LINK));
    assert_eq!(response.headers().typed_get::<Link>(), Some(Link::try_core_context().unwrap()));
}

#[test]
fn a_page_in_a_json_array_carries_the_link_of_the_request_it_answers() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let (request, response) = response_to(&query, Answer::outcome(fast_vehicles(2)), &linking_endpoint());
    assert!(request.headers().contains_key(LINK));
    assert_eq!(link_lines(response.headers()), link_lines(request.headers()));
}

#[test]
fn a_problem_answer_carries_no_link() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let answer = Answer::problem(problem(ErrorType::ResourceNotFound, None));
    let (request, response) = response_to(&retrieve, answer, &linking_endpoint());
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert!(request.headers().contains_key(LINK));
    assert!(!response.headers().contains_key(LINK));
}

#[test]
fn a_multi_status_answer_carries_no_link() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let (request, response) = response_to(&delete, Answer::outcome(BatchOutcome::Partial(refused())), &linking_endpoint());
    assert_eq!(response.status(), StatusCode::MULTI_STATUS);
    assert!(request.headers().contains_key(LINK));
    assert!(!response.headers().contains_key(LINK));
}

#[test]
fn an_unchecked_answer_whose_body_is_not_json_fails_the_decoding_of_its_body() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let garbled = UncheckedAnswer::builder()
        .status(StatusCode::OK)
        .media_type("text/plain".parse::<MediaTypeBuf>().unwrap())
        .body("x")
        .build();
    let error = answered(&retrieve, Answer::unchecked(garbled)).unwrap_err();
    assert!(matches!(error, ResponseError::Body { status: StatusCode::OK, .. }), "{error:?}");
}
