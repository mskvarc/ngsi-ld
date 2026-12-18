//! The stored `@context` operations (clauses 5.13, 6.29 and 6.30).

use crate::{
    fixtures::{context, endpoint, endpoint_with, header_value, link_of, response},
    links::context_link,
};
use bytes::Bytes;
use headers::{Header, IfNoneMatch};
use http::{Method, Request, StatusCode, header};
use iri_rs::{IriBuf, IriRefBuf};
use ngsi_ld::{
    http::{
        BodyError,
        ContextDelivery,
        QueryParameter,
        ResponseError,
        UncheckedRequest,
        headers::{NgsiLdTenant, OptionalHeader},
        operation::{
            AddContext,
            ContextDeletion,
            ContextKindFilter,
            DeleteContext,
            ListContextDetails,
            ListContexts,
            Operation,
            ServeContext,
            ServeContextDetails,
            ServeContextWithCore,
        },
    },
    model::{
        ConformanceVersion,
        Context,
        ContextEntry,
        ContextId,
        DocumentErrorKind,
        ErrorType,
        InlineContext,
        JsonType,
        MemberError,
        StoredContextKind,
        Tenant,
    },
};
use pretty_assertions::assert_eq;
use std::str;
use url::Url;

/// `C`.
const C: &str = "urn:ngsi-ld:context:c1";

/// The body of Add @context with `inline`.
const INLINE_DOCUMENT: &str = r#"{"@context":{"speed":"https://example.org/speed"}}"#;

/// The metadata of a cached remote context, with every member.
const CACHED: &str = concat!(
    r#"{"URL":"https://example.org/context.jsonld","localId":"urn:ngsi-ld:context:c1","kind":"Cached","#,
    r#""createdAt":"2024-05-01T10:00:00Z","expiresAt":"2024-05-02T10:00:00Z","lastUsage":"2024-05-01T11:00:00Z","#,
    r#""numberOfHits":3,"extraInfo":{"etag":"x1"}}"#
);

/// The metadata of a context the broker hosts, with the mandatory members only.
const HOSTED: &str = concat!(
    r#"{"URL":"http://broker.test/ngsi-ld/v1/jsonldContexts/urn:ngsi-ld:context:c1","localId":"urn:ngsi-ld:context:c1","#,
    r#""kind":"Hosted","createdAt":"2024-05-01T10:00:00Z"}"#
);

/// `inline`.
fn inline() -> Context {
    Context::Single(ContextEntry::Inline(
        r#"{"speed":"https://example.org/speed"}"#.parse::<InlineContext>().unwrap(),
    ))
}

/// `C`.
fn c() -> ContextId {
    C.parse().unwrap()
}

/// The text of a request body.
fn body_text(request: &Request<Bytes>) -> &str {
    str::from_utf8(request.body()).unwrap()
}

/// The request an operation builds against the binding endpoint, on the default tenant.
fn built(operation: &impl Operation) -> Request<Bytes> {
    operation.to_request(&endpoint()).unwrap()
}

/// A problem body of type `name`.
fn problem(name: &str) -> String {
    format!(r#"{{"type":"https://uri.etsi.org/ngsi-ld/errors/{name}","title":"{name}"}}"#)
}

/// Whether `error` is a problem of type `expected` with `status`.
fn is_problem(error: &ResponseError, expected: &ErrorType, status: u16) -> bool {
    matches!(error, ResponseError::Problem { status: found, details, .. } if *found == status && details.error_type.as_ref() == Some(expected))
}

#[test]
fn add_posts_the_local_context_as_json_ld_without_a_link_header() {
    let context = inline();
    let request = built(&AddContext::builder().context(&context).build());
    assert_eq!(request.method(), Method::POST);
    assert_eq!(request.uri().path(), "/ngsi-ld/v1/jsonldContexts");
    assert_eq!(request.uri().query(), None);
    assert_eq!(header_value(&request, &header::CONTENT_TYPE), Some("application/ld+json"));
    assert_eq!(link_of(&request), None);
    assert_eq!(header_value(&request, &header::ACCEPT), None);
    assert_eq!(
        header_value(&request, &header::CONTENT_LENGTH),
        Some(INLINE_DOCUMENT.len().to_string().as_str())
    );
    assert_eq!(body_text(&request), INLINE_DOCUMENT);
}

#[test]
fn add_never_adds_the_clients_own_context() {
    let context = inline();
    let with_link = built(&AddContext::builder().context(&context).build());
    let in_body = AddContext::builder()
        .context(&context)
        .build()
        .to_request(&endpoint_with(ContextDelivery::LdJsonBody))
        .unwrap();
    assert_eq!(in_body.headers(), with_link.headers());
    assert_eq!(body_text(&in_body), INLINE_DOCUMENT);
}

#[test]
fn add_is_sent_without_the_profile_an_endpoint_states_for_its_context() {
    let context = inline();
    let add = AddContext::builder().context(&context).build();
    let profile = IriBuf::new("https://uri.etsi.org/ngsi-ld/profile/version").unwrap();
    for delivery in [ContextDelivery::JsonWithLink, ContextDelivery::LdJsonBody, ContextDelivery::MergePatchWithLink] {
        let profiled = endpoint_with(delivery).with_context_profile(profile.clone()).unwrap();
        let request = add.to_request(&profiled).unwrap();
        assert_eq!(request.headers(), built(&add).headers(), "{delivery}");
        assert_eq!(body_text(&request), INLINE_DOCUMENT, "{delivery}");
    }
}

#[test]
fn list_asks_for_urls_or_details_of_one_kind_or_every_kind() {
    let every = built(&ListContexts::default());
    assert_eq!(every.method(), Method::GET);
    assert_eq!(every.uri().path(), "/ngsi-ld/v1/jsonldContexts");
    assert_eq!(every.uri().query(), None);
    assert_eq!(header_value(&every, &header::ACCEPT), Some("application/json"));
    assert_eq!(link_of(&every), Some(context_link()));
    let mut hosted = ListContexts::default();
    hosted.kind = Some(ContextKindFilter::Hosted);
    assert_eq!(built(&hosted).uri().query(), Some("kind=Hosted"));
    let cached = ListContextDetails::builder().kind(ContextKindFilter::Cached).build();
    assert_eq!(built(&cached).uri().query(), Some("details=true&kind=Cached"));
    assert_eq!(built(&ListContextDetails::default()).uri().query(), Some("details=true"));
}

#[test]
fn serve_names_the_context_in_one_path_segment() {
    let id = c();
    let serve = built(&ServeContext::builder().id(&id).build());
    assert_eq!(serve.method(), Method::GET);
    assert_eq!(serve.uri().path(), "/ngsi-ld/v1/jsonldContexts/urn:ngsi-ld:context:c1");
    assert_eq!(serve.uri().query(), None);
    assert_eq!(header_value(&serve, &header::ACCEPT), Some("application/json"));
    assert_eq!(built(&ServeContextDetails::builder().id(&id).build()).uri().query(), Some("details=true"));
    let cached: ContextId = "https://example.org/context.jsonld".parse().unwrap();
    assert_eq!(
        built(&ServeContext::builder().id(&cached).build()).uri().path(),
        "/ngsi-ld/v1/jsonldContexts/https:%2F%2Fexample.org%2Fcontext.jsonld"
    );
}

/// The answer of Serve @context with `core`: the stored context's original location, then the core context's.
const WITH_CORE: &str = concat!(
    r#"{"@context":["https://example.org/context.jsonld","#,
    r#""https://uri.etsi.org/ngsi-ld/v1/ngsi-ld-core-context-v1.9.jsonld"]}"#
);

/// Serve @context with `core=1.9` of `id`.
fn with_core(id: &ContextId) -> ServeContextWithCore<'_> {
    ServeContextWithCore::builder().id(id).core(ConformanceVersion::new(1, 9)).build()
}

#[test]
fn serve_with_core_states_core_and_never_details() {
    // ETSI TS 104 175 clause 13.4.4 answers `core` beside `details` with a BadRequest, `details=false` included.
    let id = c();
    let request = built(&with_core(&id));
    assert_eq!(request.method(), Method::GET);
    assert_eq!(request.uri().path(), "/ngsi-ld/v1/jsonldContexts/urn:ngsi-ld:context:c1");
    assert_eq!(request.uri().query(), Some("core=1.9"));
    assert_eq!(header_value(&request, &header::ACCEPT), Some("application/json"));
    assert_eq!(link_of(&request), Some(context_link()));
    assert!(request.body().is_empty());
    let tenant: Tenant = "t1".parse().unwrap();
    let on_tenant = with_core(&id).to_request(&endpoint().with_tenant(tenant)).unwrap();
    assert_eq!(header_value(&on_tenant, NgsiLdTenant::name()), Some("t1"));
}

#[test]
fn serve_with_core_reads_the_two_references_in_the_order_served() {
    let id = c();
    let served = with_core(&id).decode(&context(), response(200, &[], WITH_CORE)).unwrap();
    let reference = |text: &str| ContextEntry::Reference(IriRefBuf::new(text.to_owned()).unwrap());
    assert_eq!(
        served,
        Context::Multiple(vec![
            reference("https://example.org/context.jsonld"),
            reference("https://uri.etsi.org/ngsi-ld/v1/ngsi-ld-core-context-v1.9.jsonld"),
        ])
    );
}

#[test]
fn serve_with_core_reports_an_unknown_context_and_a_bad_request_as_problems() {
    let id = c();
    let error = with_core(&id)
        .decode(
            &context(),
            response(404, &[(&header::CONTENT_TYPE, "application/json")], &problem("ResourceNotFound")),
        )
        .unwrap_err();
    assert!(is_problem(&error, &ErrorType::ResourceNotFound, 404), "{error:?}");
    let error = with_core(&id)
        .decode(
            &context(),
            response(400, &[(&header::CONTENT_TYPE, "application/json")], &problem("BadRequestData")),
        )
        .unwrap_err();
    assert!(is_problem(&error, &ErrorType::BadRequestData, 400), "{error:?}");
}

#[test]
fn the_unchecked_path_writes_core_as_written_beside_details() {
    // The negative cases of ETSI TS 104 175 clause 13.4.4: `core` with `details`, and a `core` that is no version.
    let id = c();
    let details = UncheckedRequest::try_from_operation(&ServeContextDetails::builder().id(&id).build(), &endpoint())
        .unwrap()
        .query_parameter(QueryParameter::Core, "1.9")
        .unwrap();
    assert_eq!(details.as_request().uri().query(), Some("details=true&core=1.9"));
    let not_a_version = UncheckedRequest::try_from_operation(&with_core(&id), &endpoint())
        .unwrap()
        .query_parameter(QueryParameter::Core, "latest")
        .unwrap();
    assert_eq!(not_a_version.as_request().uri().query(), Some("core=latest"));
    assert_eq!("core".parse::<QueryParameter>().unwrap(), QueryParameter::Core);
}

#[test]
fn delete_removes_or_reloads_the_context() {
    let id = c();
    let delete = built(&DeleteContext::builder().id(&id).build());
    assert_eq!(delete.method(), Method::DELETE);
    assert_eq!(delete.uri().path(), "/ngsi-ld/v1/jsonldContexts/urn:ngsi-ld:context:c1");
    assert_eq!(delete.uri().query(), None);
    assert!(delete.body().is_empty());
    assert_eq!(header_value(&delete, &header::ACCEPT), None);
    let reload = built(&DeleteContext::builder().id(&id).deletion(ContextDeletion::Reload).build());
    assert_eq!(reload.uri().query(), Some("reload=true"));
}

#[test]
fn every_stored_context_operation_names_its_tenant() {
    let tenant: Tenant = "t1".parse().unwrap();
    let context = inline();
    let id = c();
    let requests = [
        AddContext::builder()
            .context(&context)
            .build()
            .to_request(&endpoint().with_tenant(tenant.clone())),
        ListContexts::default().to_request(&endpoint().with_tenant(tenant.clone())),
        ServeContext::builder().id(&id).build().to_request(&endpoint().with_tenant(tenant.clone())),
        DeleteContext::builder().id(&id).build().to_request(&endpoint().with_tenant(tenant)),
    ];
    for request in requests {
        assert_eq!(header_value(&request.unwrap(), NgsiLdTenant::name()), Some("t1"));
    }
}

#[test]
fn add_names_the_stored_context_by_the_location_of_its_201() {
    let stored = inline();
    let add = AddContext::builder().context(&stored).build();
    let location = format!("/ngsi-ld/v1/jsonldContexts/{C}");
    let created = add.decode(&context(), response(201, &[(&header::LOCATION, &location)], "")).unwrap();
    assert_eq!(created.location, OptionalHeader::Valid(IriRefBuf::new(location).unwrap()));
    assert_eq!(created.id(), Some(c()));
    let absent = add.decode(&context(), response(201, &[], "")).unwrap();
    assert_eq!(absent.id(), None);
    assert_eq!(absent.location, OptionalHeader::Absent);
    let error = add.decode(&context(), response(200, &[], "")).unwrap_err();
    assert!(matches!(error, ResponseError::UnexpectedStatus { .. }), "{error:?}");
    let error = add
        .decode(
            &context(),
            response(400, &[(&header::CONTENT_TYPE, "application/json")], &problem("BadRequestData")),
        )
        .unwrap_err();
    assert!(is_problem(&error, &ErrorType::BadRequestData, 400), "{error:?}");
}

#[test]
fn list_reads_urls_or_metadata() {
    let urls = ListContexts::default()
        .decode(
            &context(),
            response(
                200,
                &[],
                r#"["https://example.org/context.jsonld","http://broker.test/ngsi-ld/v1/jsonldContexts/urn:ngsi-ld:context:c1"]"#,
            ),
        )
        .unwrap();
    assert_eq!(
        urls,
        [
            Url::parse("https://example.org/context.jsonld").unwrap(),
            Url::parse("http://broker.test/ngsi-ld/v1/jsonldContexts/urn:ngsi-ld:context:c1").unwrap()
        ]
    );
    let error = ListContexts::default().decode(&context(), response(200, &[], "[1]")).unwrap_err();
    let ResponseError::Body { source, .. } = error else {
        panic!("expected a body error, got {error:?}")
    };
    let BodyError::Document(error) = *source else {
        panic!("expected a document error, got {source:?}")
    };
    assert!(matches!(
        error.kind,
        DocumentErrorKind::Member(MemberError::WrongShape {
            expected: JsonType::String,
            ..
        })
    ));
    assert_eq!(error.path.to_string(), "0");
    let details = ListContextDetails::default()
        .decode(&context(), response(200, &[], &format!("[{HOSTED}]")))
        .unwrap();
    assert_eq!(details.len(), 1);
    assert_eq!(details[0].kind, StoredContextKind::Hosted);
}

#[test]
fn serve_reads_the_context_or_its_metadata_and_a_cached_context_is_a_problem() {
    let id = c();
    let served = ServeContext::builder()
        .id(&id)
        .build()
        .decode(&context(), response(200, &[], INLINE_DOCUMENT))
        .unwrap();
    assert_eq!(served, inline());
    let metadata = ServeContextDetails::builder()
        .id(&id)
        .build()
        .decode(&context(), response(200, &[], CACHED))
        .unwrap();
    assert_eq!(metadata.number_of_hits, Some(3));
    let error = ServeContext::builder()
        .id(&id)
        .build()
        .decode(
            &context(),
            response(422, &[(&header::CONTENT_TYPE, "application/json")], &problem("OperationNotSupported")),
        )
        .unwrap_err();
    assert!(is_problem(&error, &ErrorType::OperationNotSupported, 422), "{error:?}");
    let error = ServeContext::builder()
        .id(&id)
        .build()
        .decode(
            &context(),
            response(404, &[(&header::CONTENT_TYPE, "application/json")], &problem("ResourceNotFound")),
        )
        .unwrap_err();
    assert!(is_problem(&error, &ErrorType::ResourceNotFound, 404), "{error:?}");
}

#[test]
fn a_conditional_serve_goes_out_and_its_304_comes_back_as_an_unexpected_status_with_its_head() {
    // Table 6.30.3.1-2 defines 200, 400, 404 and 422 for Serve @context and no conditional request, so a caller who
    // adds `If-None-Match` through the endpoint gets the 304 reported as a status the operation does not define,
    // with the head (and its `ETag`) kept.
    let id = c();
    let conditional = endpoint().with_header(IfNoneMatch::any()).unwrap();
    let request = ServeContext::builder().id(&id).build().to_request(&conditional).unwrap();
    assert_eq!(request.headers()[&header::IF_NONE_MATCH], "*");
    let error = ServeContext::builder()
        .id(&id)
        .build()
        .decode(&context(), response(304, &[(&header::ETAG, "\"v1\"")], ""))
        .unwrap_err();
    assert!(
        matches!(
            error,
            ResponseError::UnexpectedStatus {
                status: StatusCode::NOT_MODIFIED,
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(error.head().headers()[&header::ETAG], "\"v1\"");
    let error = ServeContextDetails::builder()
        .id(&id)
        .build()
        .decode(&context(), response(304, &[(&header::ETAG, "\"v1\"")], ""))
        .unwrap_err();
    assert!(
        matches!(
            error,
            ResponseError::UnexpectedStatus {
                status: StatusCode::NOT_MODIFIED,
                ..
            }
        ),
        "{error:?}"
    );
}

#[test]
fn delete_answers_204_and_a_failed_reload_is_a_problem() {
    let id = c();
    let delete = DeleteContext::builder().id(&id).build();
    delete.decode(&context(), response(204, &[], "")).unwrap();
    let error = delete.decode(&context(), response(200, &[], "")).unwrap_err();
    assert!(matches!(error, ResponseError::UnexpectedStatus { .. }), "{error:?}");
    let reload = DeleteContext::builder().id(&id).deletion(ContextDeletion::Reload).build();
    let error = reload
        .decode(
            &context(),
            response(504, &[(&header::CONTENT_TYPE, "application/json")], &problem("LdContextNotAvailable")),
        )
        .unwrap_err();
    assert!(is_problem(&error, &ErrorType::LdContextNotAvailable, 504), "{error:?}");
}
