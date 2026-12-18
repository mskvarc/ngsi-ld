use crate::{
    answering::{answered, exchanged_on},
    fixtures::{ROOT, endpoint, fast_vehicles, refused, returned_vehicle, vehicle_id, vehicles},
};
use headers::HeaderMapExt;
use http::{
    HeaderName,
    HeaderValue,
    StatusCode,
    header::{CONTENT_TYPE, LINK, RETRY_AFTER},
};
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
    model::{ErrorType, Lossless, ProblemDetails},
    scripted::{Answer, Expectation, Script, ScriptError, UncheckedAnswer},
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
fn a_problem_whose_status_member_is_an_error_status_is_answered_with_it_whatever_its_type() {
    for (error_type, status) in [
        (ErrorType::InternalError, StatusCode::SERVICE_UNAVAILABLE),
        (ErrorType::ResourceNotFound, StatusCode::GONE),
    ] {
        let details = problem(error_type, Some(status.as_u16()));
        // The answer owns its problem, and the comparison keeps the problem scripted.
        assert_eq!(problem_read(details.clone()), (status, details));
    }
}

#[test]
fn a_problem_whose_status_member_is_no_error_status_is_answered_with_the_status_of_its_type() {
    let details = problem(ErrorType::ResourceNotFound, Some(200));
    // The answer owns its problem, and the comparison keeps the problem scripted.
    assert_eq!(problem_read(details.clone()), (StatusCode::NOT_FOUND, details));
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

/// The `Link` lines of a request or a response.
fn link_lines(headers: &http::HeaderMap) -> Vec<&HeaderValue> {
    headers.get_all(LINK).iter().collect()
}

#[test]
fn an_answer_with_a_body_carries_the_link_of_the_request_it_answers() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let answer = Answer::outcome(Retrieved::builder().body(returned_vehicle(id.as_str(), 80)).build());
    let (request, response) = exchanged_on(linking_endpoint(), &retrieve, answer);
    assert_eq!(response.status(), StatusCode::OK);
    assert!(request.headers().contains_key(LINK));
    assert_eq!(link_lines(response.headers()), link_lines(request.headers()));
}

#[test]
fn an_answer_with_a_body_to_a_request_without_link_carries_the_link_to_the_core_context() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let answer = Answer::outcome(Retrieved::builder().body(returned_vehicle(id.as_str(), 80)).build());
    let (request, response) = exchanged_on(endpoint(), &retrieve, answer);
    assert!(!request.headers().contains_key(LINK));
    assert_eq!(response.headers().typed_get::<Link>(), Some(Link::try_core_context().unwrap()));
}

#[test]
fn a_page_in_a_json_array_carries_the_link_of_the_request_it_answers() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let (request, response) = exchanged_on(linking_endpoint(), &query, Answer::outcome(fast_vehicles(2)));
    assert!(request.headers().contains_key(LINK));
    assert_eq!(link_lines(response.headers()), link_lines(request.headers()));
}

#[test]
fn a_problem_answer_carries_no_link() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let answer = Answer::problem(problem(ErrorType::ResourceNotFound, None));
    let (request, response) = exchanged_on(linking_endpoint(), &retrieve, answer);
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert!(request.headers().contains_key(LINK));
    assert!(!response.headers().contains_key(LINK));
}

#[test]
fn a_multi_status_answer_carries_no_link() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let (request, response) = exchanged_on(linking_endpoint(), &delete, Answer::outcome(BatchOutcome::Partial(refused())));
    assert_eq!(response.status(), StatusCode::MULTI_STATUS);
    assert!(request.headers().contains_key(LINK));
    assert!(!response.headers().contains_key(LINK));
}

#[test]
fn an_unchecked_answer_carries_its_header_fields_after_its_content_type_as_given() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    let unavailable = UncheckedAnswer::builder()
        .status(StatusCode::SERVICE_UNAVAILABLE)
        .media_type("text/plain".parse::<MediaTypeBuf>().unwrap())
        .header(RETRY_AFTER, HeaderValue::from_static("5"))
        .header(LINK, HeaderValue::from_static("<https://example.org/a>; rel=\"help\""))
        .header(LINK, HeaderValue::from_static("<https://example.org/b>; rel=\"help\""))
        .body("down")
        .build();
    let (_, response) = exchanged_on(endpoint(), &delete, Answer::unchecked(unavailable));
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    let names: Vec<&str> = response.headers().keys().map(HeaderName::as_str).collect();
    assert_eq!(names, [CONTENT_TYPE.as_str(), RETRY_AFTER.as_str(), LINK.as_str()]);
    assert_eq!(response.headers()[RETRY_AFTER], "5");
    assert_eq!(
        link_lines(response.headers()),
        [
            &HeaderValue::from_static("<https://example.org/a>; rel=\"help\""),
            &HeaderValue::from_static("<https://example.org/b>; rel=\"help\"")
        ]
    );
    assert_eq!(response.body().as_ref(), b"down");
}

#[test]
fn a_relative_next_link_of_an_unchecked_page_is_read_resolved_against_the_request() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let page = UncheckedAnswer::builder()
        .status(StatusCode::OK)
        .media_type("application/json".parse::<MediaTypeBuf>().unwrap())
        .header(LINK, HeaderValue::from_static("</ngsi-ld/v1/entities?type=Vehicle&offset=2>; rel=\"next\""))
        .body("[]")
        .build();
    let read = answered(&query, Answer::unchecked(page)).unwrap();
    assert_eq!(read.items().len(), 0);
    assert_eq!(
        read.next().map(Url::as_str),
        Some("http://broker.test/ngsi-ld/v1/entities?type=Vehicle&offset=2")
    );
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
