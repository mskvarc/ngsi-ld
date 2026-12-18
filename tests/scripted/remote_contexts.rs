use bytes::Bytes;
use http::{
    HeaderValue,
    Method,
    Request,
    Response,
    StatusCode,
    header::{ALLOW, CACHE_CONTROL, CONTENT_TYPE, ETAG, LOCATION},
};
use iri_rs::IriRefBuf;
use mediatype::MediaTypeBuf;
use ngsi_ld::{
    model::{APPLICATION_JSON, Context, LocalContext},
    scripted::{ContextAnswer, RemoteContextError, RemoteContexts, UncheckedAnswer},
};
use pretty_assertions::assert_eq;
use std::{str, time::Duration};
use url::Url;

/// Remote contexts serving below `http://contexts.test/fleet/`.
fn fleet() -> RemoteContexts {
    RemoteContexts::new(Url::parse("http://contexts.test/fleet/").unwrap())
}

/// A context document naming the attribute `speed` by `iri`.
fn naming_speed(iri: &str) -> LocalContext {
    LocalContext::parse(&format!(r#"{{"@context": {{"speed": "{iri}"}}}}"#)).unwrap()
}

/// The context document of the vehicles.
fn vehicle() -> LocalContext {
    naming_speed("https://example.org/speed")
}

/// A request of `method` for `path` below the base URL of [`fleet`].
fn request(method: Method, path: &str) -> Request<Bytes> {
    Request::builder()
        .method(method)
        .uri(format!("http://contexts.test/fleet/{path}"))
        .body(Bytes::new())
        .unwrap()
}

/// The answer of `contexts` to a download of `path`.
fn download(contexts: &RemoteContexts, path: &str) -> Response<Bytes> {
    contexts.respond(&request(Method::GET, path))
}

/// The context document a successful download read.
fn document(response: &Response<Bytes>) -> LocalContext {
    assert_eq!(response.status(), StatusCode::OK);
    LocalContext::parse(str::from_utf8(response.body()).unwrap()).unwrap()
}

/// The header fields of `response`, in order, as text.
fn fields(response: &Response<Bytes>) -> Vec<(String, String)> {
    response
        .headers()
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_str().unwrap().to_owned()))
        .collect()
}

/// A field `name: value` as [`fields`] lists it.
fn field(name: &str, value: &str) -> (String, String) {
    (name.to_owned(), value.to_owned())
}

/// An answer of `status` with no body.
fn bare(status: StatusCode) -> ContextAnswer {
    ContextAnswer::unchecked(UncheckedAnswer::builder().status(status).build())
}

#[test]
fn a_document_is_answered_with_200_as_application_ld_json_and_reads_back_equal() {
    let contexts = fleet();
    let url = contexts.serve("vehicle.jsonld", ContextAnswer::document(&vehicle())).unwrap();
    assert_eq!(url.as_str(), "http://contexts.test/fleet/vehicle.jsonld");
    let response = download(&contexts, "vehicle.jsonld");
    assert_eq!(fields(&response), [field("content-type", "application/ld+json")]);
    assert_eq!(response.body(), vehicle().render().to_string().as_bytes());
    assert_eq!(document(&response), vehicle());
}

#[test]
fn a_document_carries_the_media_type_and_the_header_fields_it_was_given_in_order() {
    let contexts = fleet();
    let answer = ContextAnswer::document(&vehicle())
        .header(CACHE_CONTROL, HeaderValue::from_static("public, max-age=1, s-maxage=3600"))
        .media_type(APPLICATION_JSON)
        .header(ETAG, HeaderValue::from_static("\"v1\""));
    contexts.serve("vehicle.jsonld", answer).unwrap();
    let response = download(&contexts, "vehicle.jsonld");
    assert_eq!(
        fields(&response),
        [
            field("content-type", "application/json"),
            field("cache-control", "public, max-age=1, s-maxage=3600"),
            field("etag", "\"v1\""),
        ]
    );
    assert_eq!(document(&response), vehicle());
}

#[test]
fn a_media_type_is_sent_as_it_was_written() {
    let contexts = fleet();
    let shouted: MediaTypeBuf = "APPLICATION/LD+JSON".parse().unwrap();
    contexts
        .serve("vehicle.jsonld", ContextAnswer::document(&vehicle()).media_type(shouted))
        .unwrap();
    assert_eq!(download(&contexts, "vehicle.jsonld").headers()[CONTENT_TYPE], "APPLICATION/LD+JSON");
}

#[test]
fn an_unchecked_answer_is_sent_as_it_is_with_the_fields_added_to_it() {
    let contexts = fleet();
    let page = UncheckedAnswer::builder()
        .status(StatusCode::FOUND)
        .media_type("text/html".parse::<MediaTypeBuf>().unwrap())
        .header(LOCATION, HeaderValue::from_static("vehicle.jsonld"))
        .body("<html></html>")
        .build();
    let answer = ContextAnswer::unchecked(page).header(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    contexts.serve("page", answer).unwrap();
    let response = download(&contexts, "page");
    assert_eq!(response.status(), StatusCode::FOUND);
    assert_eq!(
        fields(&response),
        [
            field("content-type", "text/html"),
            field("location", "vehicle.jsonld"),
            field("cache-control", "no-store")
        ]
    );
    assert_eq!(response.body(), "<html></html>");
}

#[test]
fn a_path_where_nothing_is_served_and_a_path_outside_the_base_url_are_answered_with_404() {
    let contexts = fleet();
    contexts.serve("vehicle.jsonld", ContextAnswer::document(&vehicle())).unwrap();
    let outside = Request::get("http://contexts.test/vehicle.jsonld").body(Bytes::new()).unwrap();
    for response in [
        download(&contexts, "missing.jsonld"),
        download(&contexts, "vehicle.jsonld/"),
        contexts.respond(&outside),
    ] {
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert!(response.headers().is_empty());
        assert!(response.body().is_empty());
    }
}

#[test]
fn a_request_of_another_method_is_answered_with_405_and_the_methods_allowed() {
    let contexts = fleet();
    contexts.serve("vehicle.jsonld", ContextAnswer::document(&vehicle())).unwrap();
    for method in [Method::POST, Method::PUT, Method::DELETE] {
        let response = contexts.respond(&request(method, "vehicle.jsonld"));
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(response.headers()[ALLOW], "GET, HEAD");
        assert!(response.body().is_empty());
    }
}

#[test]
fn a_head_request_is_answered_with_the_status_and_fields_of_the_document_and_no_body() {
    let contexts = fleet();
    let answer = ContextAnswer::document(&vehicle()).header(CACHE_CONTROL, HeaderValue::from_static("max-age=60"));
    contexts.serve("vehicle.jsonld", answer).unwrap();
    let response = contexts.respond(&request(Method::HEAD, "vehicle.jsonld"));
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        fields(&response),
        [field("content-type", "application/ld+json"), field("cache-control", "max-age=60")]
    );
    assert!(response.body().is_empty());
}

#[test]
fn serving_again_at_a_path_replaces_what_it_serves() {
    let contexts = fleet();
    contexts.serve("vehicle.jsonld", ContextAnswer::document(&vehicle())).unwrap();
    assert_eq!(document(&download(&contexts, "vehicle.jsonld")), vehicle());
    let renamed = naming_speed("https://example.org/velocity");
    contexts.serve("vehicle.jsonld", ContextAnswer::document(&renamed)).unwrap();
    assert_eq!(document(&download(&contexts, "vehicle.jsonld")), renamed);
    assert_eq!(document(&download(&contexts, "vehicle.jsonld")), renamed);
}

#[test]
fn answers_in_turn_are_given_in_turn_and_the_last_one_repeats() {
    let contexts = fleet();
    let renamed = naming_speed("https://example.org/velocity");
    contexts
        .serve_in_turn(
            "vehicle.jsonld",
            ContextAnswer::document(&vehicle()),
            [bare(StatusCode::SERVICE_UNAVAILABLE), ContextAnswer::document(&renamed)],
        )
        .unwrap();
    assert_eq!(document(&download(&contexts, "vehicle.jsonld")), vehicle());
    assert_eq!(download(&contexts, "vehicle.jsonld").status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(document(&download(&contexts, "vehicle.jsonld")), renamed);
    assert_eq!(document(&download(&contexts, "vehicle.jsonld")), renamed);
}

#[test]
fn serving_again_starts_the_answers_in_turn_again() {
    let contexts = fleet();
    let in_turn = || {
        contexts
            .serve_in_turn("vehicle.jsonld", ContextAnswer::document(&vehicle()), [bare(StatusCode::GONE)])
            .unwrap()
    };
    in_turn();
    assert_eq!(download(&contexts, "vehicle.jsonld").status(), StatusCode::OK);
    assert_eq!(download(&contexts, "vehicle.jsonld").status(), StatusCode::GONE);
    in_turn();
    assert_eq!(download(&contexts, "vehicle.jsonld").status(), StatusCode::OK);
}

#[test]
fn a_document_below_a_prefix_answers_the_prefix_and_every_path_below_it() {
    let contexts = fleet();
    let url = contexts.serve_below("cars/", ContextAnswer::document(&vehicle())).unwrap();
    assert_eq!(url.as_str(), "http://contexts.test/fleet/cars/");
    for path in ["cars", "cars/", "cars/1", "cars/east/2.jsonld"] {
        assert_eq!(document(&download(&contexts, path)), vehicle(), "{path}");
    }
    for path in ["cars-1", "vans/1"] {
        assert_eq!(download(&contexts, path).status(), StatusCode::NOT_FOUND, "{path}");
    }
}

#[test]
fn the_document_served_last_answers_a_path_both_a_path_and_a_prefix_cover() {
    let contexts = fleet();
    let (first, below, last) = (
        naming_speed("https://example.org/first"),
        naming_speed("https://example.org/below"),
        naming_speed("https://example.org/last"),
    );
    contexts.serve("cars/1", ContextAnswer::document(&first)).unwrap();
    assert_eq!(document(&download(&contexts, "cars/1")), first);
    contexts.serve_below("cars/", ContextAnswer::document(&below)).unwrap();
    assert_eq!(document(&download(&contexts, "cars/1")), below);
    contexts.serve("cars/1", ContextAnswer::document(&last)).unwrap();
    assert_eq!(document(&download(&contexts, "cars/1")), last);
    assert_eq!(document(&download(&contexts, "cars/2")), below);
}

#[test]
fn a_request_path_compares_percent_decoded_whatever_its_host_port_and_query() {
    let contexts = fleet();
    contexts.serve("cars/vehicle v2.jsonld", ContextAnswer::document(&vehicle())).unwrap();
    let elsewhere = Request::get("http://127.0.0.1:8080/fleet/%63ars/vehicle%20v2.jsonld?v=2")
        .body(Bytes::new())
        .unwrap();
    assert_eq!(document(&contexts.respond(&elsewhere)), vehicle());
}

#[test]
fn the_downloads_of_a_path_count_its_get_requests_before_and_after_it_was_replaced() {
    let contexts = fleet();
    contexts.serve("vehicle.jsonld", ContextAnswer::document(&vehicle())).unwrap();
    assert_eq!(download(&contexts, "vehicle.jsonld").status(), StatusCode::OK);
    assert_eq!(download(&contexts, "vehicle.jsonld").status(), StatusCode::OK);
    contexts.serve("vehicle.jsonld", bare(StatusCode::GONE)).unwrap();
    assert_eq!(download(&contexts, "vehicle.jsonld").status(), StatusCode::GONE);
    assert_eq!(contexts.respond(&request(Method::HEAD, "vehicle.jsonld")).status(), StatusCode::GONE);
    assert_eq!(
        contexts.respond(&request(Method::POST, "vehicle.jsonld")).status(),
        StatusCode::METHOD_NOT_ALLOWED
    );
    assert_eq!(download(&contexts, "vehicle%2Ejsonld").status(), StatusCode::GONE);
    assert_eq!(download(&contexts, "missing.jsonld").status(), StatusCode::NOT_FOUND);
    assert_eq!(contexts.downloads("vehicle.jsonld").unwrap(), 4);
    assert_eq!(contexts.downloads("missing.jsonld").unwrap(), 1);
    assert_eq!(contexts.downloads("never.jsonld").unwrap(), 0);
}

#[test]
fn every_request_answered_is_kept_as_it_was_received_in_order() {
    let contexts = fleet();
    contexts.serve("vehicle.jsonld", ContextAnswer::document(&vehicle())).unwrap();
    assert_eq!(download(&contexts, "vehicle.jsonld").status(), StatusCode::OK);
    assert_eq!(
        contexts.respond(&request(Method::POST, "vehicle.jsonld")).status(),
        StatusCode::METHOD_NOT_ALLOWED
    );
    assert_eq!(download(&contexts, "missing.jsonld").status(), StatusCode::NOT_FOUND);
    let received: Vec<_> = contexts
        .received()
        .iter()
        .map(|request| (request.method().clone(), request.uri().to_string()))
        .collect();
    assert_eq!(
        received,
        [
            (Method::GET, "http://contexts.test/fleet/vehicle.jsonld".to_owned()),
            (Method::POST, "http://contexts.test/fleet/vehicle.jsonld".to_owned()),
            (Method::GET, "http://contexts.test/fleet/missing.jsonld".to_owned()),
        ]
    );
}

#[test]
fn a_reference_names_the_url_of_a_path_as_the_iri_of_an_at_context() {
    let contexts = fleet();
    let reference = contexts.reference("cars/vehicle.jsonld").unwrap();
    assert_eq!(reference, IriRefBuf::new("http://contexts.test/fleet/cars/vehicle.jsonld".to_owned()).unwrap());
    assert_eq!(Context::from(reference.clone()).link_target(), Some(&reference));
}

#[test]
fn a_url_that_is_no_iri_cannot_be_referenced() {
    let Err(RemoteContextError::Iri { url, .. }) = fleet().reference("cars|vans.jsonld") else {
        panic!("a URL holding `|` was referenced");
    };
    assert_eq!(url.as_str(), "http://contexts.test/fleet/cars|vans.jsonld");
}

#[test]
fn a_path_outside_the_base_url_is_refused_wherever_a_path_is_named() {
    let contexts = fleet();
    let outside = |result: Result<_, RemoteContextError>| matches!(result, Err(RemoteContextError::Outside { .. }));
    assert!(outside(contexts.serve("../vehicle.jsonld", ContextAnswer::document(&vehicle())).map(drop)));
    assert!(outside(
        contexts.serve_in_turn("vehicle.jsonld?v=2", ContextAnswer::document(&vehicle()), []).map(drop)
    ));
    assert!(outside(
        contexts.serve_below("http://other.test/fleet/", ContextAnswer::document(&vehicle())).map(drop)
    ));
    assert!(outside(contexts.reference("/vehicle.jsonld").map(drop)));
    assert!(outside(contexts.downloads("vehicle.jsonld#speed").map(drop)));
    assert_eq!(download(&contexts, "vehicle.jsonld").status(), StatusCode::NOT_FOUND);
}

#[test]
fn a_delayed_answer_is_given_at_once_without_a_server() {
    let contexts = fleet();
    contexts
        .serve("vehicle.jsonld", ContextAnswer::document(&vehicle()).delayed(Duration::from_secs(60)))
        .unwrap();
    assert_eq!(document(&download(&contexts, "vehicle.jsonld")), vehicle());
}
