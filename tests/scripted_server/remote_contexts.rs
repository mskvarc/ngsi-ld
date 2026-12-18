use crate::{LOOPBACK, assert_fast_vehicles, client, query_script};
use http::{
    HeaderValue,
    StatusCode,
    header::{CACHE_CONTROL, CONTENT_TYPE},
};
use ngsi_ld::{
    model::LocalContext,
    scripted::{Calls, ContextAnswer, RemoteContexts, Served, Server, ServerError},
};
use pretty_assertions::assert_eq;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use url::Url;

/// The context document of the vehicles.
fn vehicle() -> LocalContext {
    LocalContext::parse(r#"{"@context": {"speed": "https://example.org/speed"}}"#).unwrap()
}

/// The context document a download of `url` reads.
async fn downloaded(url: Url) -> LocalContext {
    let response = reqwest::get(url).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    LocalContext::parse(&response.text().await.unwrap()).unwrap()
}

#[tokio::test]
async fn remote_contexts_on_a_server_answer_each_download_over_http() {
    let server = Server::bind(LOOPBACK).unwrap();
    let contexts = Arc::new(RemoteContexts::new(server.url().unwrap()));
    assert_eq!(contexts.base().as_str(), format!("http://{}/", server.local_addr()));
    let serving = tokio::spawn(server.serve([Arc::clone(&contexts)]).unwrap());
    let answer = ContextAnswer::document(&vehicle()).header(CACHE_CONTROL, HeaderValue::from_static("max-age=3600"));
    let url = contexts.serve("vehicle.jsonld", answer).unwrap();
    let response = reqwest::get(url).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[CONTENT_TYPE], "application/ld+json");
    assert_eq!(response.headers()[CACHE_CONTROL], "max-age=3600");
    assert_eq!(LocalContext::parse(&response.text().await.unwrap()).unwrap(), vehicle());
    let missing = reqwest::get(contexts.base().join("missing.jsonld").unwrap()).await.unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    assert_eq!(contexts.downloads("vehicle.jsonld").unwrap(), 1);
    serving.abort();
}

#[tokio::test]
async fn a_server_serves_a_script_and_remote_contexts_below_roots_of_their_own_on_one_port() {
    let server = Server::bind(LOOPBACK).unwrap();
    let address = server.local_addr();
    let endpoint = server.endpoint().unwrap();
    let script = query_script(endpoint.clone(), Calls::Exactly(1));
    let contexts = Arc::new(RemoteContexts::new(server.url().unwrap().join("contexts/").unwrap()));
    let url = contexts.serve("vehicle.jsonld", ContextAnswer::document(&vehicle())).unwrap();
    assert_eq!(url.as_str(), format!("http://{address}/contexts/vehicle.jsonld"));
    let both = [Served::from(Arc::clone(&script)), Served::from(Arc::clone(&contexts))];
    let serving = tokio::spawn(server.serve(both).unwrap());
    assert_fast_vehicles(&client(&endpoint).entities().query().entity_type("Vehicle").send().await.unwrap());
    assert_eq!(downloaded(url).await, vehicle());
    let elsewhere = reqwest::get(format!("http://{address}/elsewhere/vehicle.jsonld")).await.unwrap();
    assert_eq!(elsewhere.status(), StatusCode::NOT_FOUND);
    script.verify().unwrap();
    assert_eq!(contexts.received().len(), 1);
    serving.abort();
}

#[tokio::test]
async fn a_delayed_context_answer_arrives_once_its_delay_has_passed_and_the_next_answer_at_once() {
    const DELAY: Duration = Duration::from_millis(400);
    let server = Server::bind(LOOPBACK).unwrap();
    let contexts = Arc::new(RemoteContexts::new(server.url().unwrap()));
    let url = contexts
        .serve_in_turn(
            "vehicle.jsonld",
            ContextAnswer::document(&vehicle()).delayed(DELAY),
            [ContextAnswer::document(&vehicle())],
        )
        .unwrap();
    let serving = tokio::spawn(server.serve([Arc::clone(&contexts)]).unwrap());
    let started = Instant::now();
    assert_eq!(downloaded(url.clone()).await, vehicle());
    assert!(started.elapsed() >= DELAY, "{:?}", started.elapsed());
    let started = Instant::now();
    assert_eq!(downloaded(url).await, vehicle());
    assert!(started.elapsed() < DELAY, "{:?}", started.elapsed());
    serving.abort();
}

#[tokio::test]
async fn remote_contexts_and_a_script_below_the_same_root_are_refused() {
    let server = Server::bind(LOOPBACK).unwrap();
    let endpoint = server.endpoint().unwrap();
    let script = query_script(endpoint.clone(), Calls::Any);
    let contexts = Arc::new(RemoteContexts::new(endpoint.base_url().clone()));
    let Err(error) = server.serve([Served::from(script), Served::from(contexts)]) else {
        panic!("a script and remote contexts below one root were served")
    };
    assert!(
        matches!(&error, ServerError::SharedRoot { base_url } if base_url == endpoint.base_url()),
        "{error:?}"
    );
}
