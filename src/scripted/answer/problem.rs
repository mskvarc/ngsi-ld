//! Problems: the answers of a request that fails (NGSI-LD clauses 6.3.2 and 6.3.3), and the one a script gives a
//! request no expectation matches.

use crate::{
    http::response::problem_response,
    model::{ErrorType, ProblemDetails},
    scripted::answer::encoded::EncodedAnswer,
};
use bytes::Bytes;
use http::{Request, StatusCode};

/// The status Table 6.3.2-1 maps `OperationNotSupported` to, the status of a request no expectation matches.
const NOT_SUPPORTED: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;

/// Returns the status `error_type` maps to, if it maps to one.
///
/// The mapping is NGSI-LD Table 6.3.2-1. A type outside the table gives `None`: `Conflict`, which Table 5.5.2-1 defines
/// and Table 6.3.2-1 does not map, and every [`ErrorType::Other`].
const fn error_status(error_type: &ErrorType) -> Option<StatusCode> {
    match error_type {
        ErrorType::AlreadyExists => Some(StatusCode::CONFLICT),
        ErrorType::BadRequestData | ErrorType::InvalidRequest => Some(StatusCode::BAD_REQUEST),
        ErrorType::InternalError => Some(StatusCode::INTERNAL_SERVER_ERROR),
        ErrorType::LdContextNotAvailable => Some(StatusCode::GATEWAY_TIMEOUT),
        ErrorType::NoMultiTenantSupport => Some(StatusCode::NOT_IMPLEMENTED),
        ErrorType::NonexistentTenant | ErrorType::ResourceNotFound => Some(StatusCode::NOT_FOUND),
        ErrorType::OperationNotSupported => Some(NOT_SUPPORTED),
        ErrorType::TooComplexQuery | ErrorType::TooManyResults => Some(StatusCode::FORBIDDEN),
        ErrorType::Conflict | ErrorType::Other(_) => None,
    }
}

/// The status a problem is answered with: its own `status` member when that is a client or server error status, 400 to
/// 599, or else the one Table 6.3.2-1 gives its type.
fn status(details: &ProblemDetails) -> Option<StatusCode> {
    details
        .status
        .and_then(|status| StatusCode::from_u16(status).ok())
        .filter(|status| status.is_client_error() || status.is_server_error())
        .or_else(|| details.error_type.as_ref().and_then(error_status))
}

/// The answer of `details` with `status`, the response of a problem.
fn answer(status: StatusCode, details: &ProblemDetails) -> EncodedAnswer {
    EncodedAnswer::from_response(problem_response(status, details))
}

/// The answer of `details`, with the status [`status`] gives it; `None` when it gives none.
pub(crate) fn encode(details: &ProblemDetails) -> Option<EncodedAnswer> {
    status(details).map(|status| answer(status, details))
}

/// The answer to `request`, which no expectation matches: an `OperationNotSupported` problem naming it.
pub(crate) fn not_supported(request: &Request<Bytes>) -> EncodedAnswer {
    let details = ProblemDetails::builder()
        .error_type(ErrorType::OperationNotSupported)
        .title("Operation not supported")
        .detail(format!("no expectation of the script matches {} {}", request.method(), request.uri()))
        .build();
    answer(NOT_SUPPORTED, &details)
}

#[cfg(test)]
mod tests {
    use crate::{
        model::{ErrorType, ProblemDetails},
        scripted::answer::problem::{encode, error_status, not_supported, status},
    };
    use bytes::Bytes;
    use http::{Request, StatusCode, header};
    use jstrict::Value as Json;
    use pretty_assertions::assert_eq;
    use std::str;

    /// The problem of a missing vehicle, of `error_type`, with `status` as its `status` member.
    fn problem(error_type: ErrorType, status: Option<u16>) -> ProblemDetails {
        ProblemDetails::builder()
            .error_type(error_type)
            .title("Resource not found.")
            .detail("urn:ngsi-ld:Vehicle:B9211 was not found")
            .maybe_status(status)
            .build()
    }

    #[test]
    fn every_error_type_of_table_6_3_2_1_maps_to_its_status() {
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
            assert_eq!(error_status(&error_type), Some(status), "{error_type}");
        }
    }

    #[test]
    fn a_type_outside_table_6_3_2_1_has_no_status() {
        assert_eq!(error_status(&ErrorType::Conflict), None);
        assert_eq!(error_status(&"https://example.org/errors/Busy".parse().unwrap()), None);
    }

    #[test]
    fn an_error_status_member_wins_over_the_status_of_the_type() {
        assert_eq!(status(&problem(ErrorType::ResourceNotFound, Some(410))), Some(StatusCode::GONE));
        assert_eq!(status(&problem(ErrorType::InternalError, Some(503))), Some(StatusCode::SERVICE_UNAVAILABLE));
    }

    #[test]
    fn a_status_member_outside_the_error_statuses_gives_way_to_the_status_of_the_type() {
        for member in [200, 302, 600] {
            assert_eq!(
                status(&problem(ErrorType::ResourceNotFound, Some(member))),
                Some(StatusCode::NOT_FOUND),
                "{member}"
            );
        }
    }

    #[test]
    fn a_type_without_a_status_takes_the_status_member() {
        assert_eq!(status(&problem(ErrorType::Conflict, Some(409))), Some(StatusCode::CONFLICT));
    }

    #[test]
    fn a_status_member_outside_the_error_statuses_gives_no_status() {
        for member in [100, 200, 204, 302, 399, 600] {
            assert_eq!(status(&problem(ErrorType::Conflict, Some(member))), None, "{member}");
        }
        assert_eq!(status(&problem(ErrorType::Conflict, Some(400))), Some(StatusCode::BAD_REQUEST));
        assert_eq!(status(&problem(ErrorType::Conflict, Some(599))), StatusCode::from_u16(599).ok());
    }

    #[test]
    fn a_problem_with_neither_a_mapped_type_nor_a_valid_status_member_has_no_status() {
        assert_eq!(status(&problem(ErrorType::Conflict, None)), None);
        assert_eq!(status(&problem(ErrorType::Conflict, Some(1000))), None);
        assert!(encode(&problem(ErrorType::Conflict, None)).is_none());
        assert_eq!(status(&ProblemDetails::default()), None);
    }

    #[test]
    fn a_problem_is_answered_as_json_without_link_and_with_its_details_as_given() {
        let details = problem(ErrorType::ResourceNotFound, None);
        let request = Request::get("http://broker.test/ngsi-ld/v1/entities").body(Bytes::new()).unwrap();
        let response = encode(&details).unwrap().respond_to(&request);
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
        assert!(response.headers().get(header::LINK).is_none());
        let body: Json = str::from_utf8(response.body()).unwrap().parse().unwrap();
        assert_eq!(ProblemDetails::from_json(&body), details);
    }

    #[test]
    fn an_unmatched_request_is_answered_with_operation_not_supported_naming_it() {
        let request = Request::delete("http://broker.test/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567")
            .body(Bytes::new())
            .unwrap();
        let response = not_supported(&request).respond_to(&request);
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body: Json = str::from_utf8(response.body()).unwrap().parse().unwrap();
        let details = ProblemDetails::from_json(&body);
        assert_eq!(details.error_type, Some(ErrorType::OperationNotSupported));
        assert_eq!(
            details.detail.as_deref(),
            Some("no expectation of the script matches DELETE http://broker.test/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567")
        );
    }
}
