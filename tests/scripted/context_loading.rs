use http::{Method, StatusCode};
use mediatype::MediaTypeBuf;
use ngsi_ld::{
    client::{Client, ContextLoadError},
    linked_data::{ContextProcessor, RemoteContextLoader},
    model::{AttributeName, Context, LocalContext},
    scripted::{ContextAnswer, RemoteContexts, UncheckedAnswer},
};
use pretty_assertions::assert_eq;
use url::Url;

/// Remote contexts serving below `http://contexts.test/fleet/`.
fn fleet() -> RemoteContexts {
    RemoteContexts::new(Url::parse("http://contexts.test/fleet/").unwrap())
}

/// A client sending through `contexts`.
fn client(contexts: &RemoteContexts) -> Client<&RemoteContexts> {
    Client::builder()
        .base_url(Url::parse("http://broker.test/ngsi-ld/v1/").unwrap())
        .transport(contexts)
        .build()
        .unwrap()
}

#[tokio::test]
async fn a_client_loads_a_remote_context_from_remote_contexts_as_its_transport() {
    let contexts = fleet();
    let vehicle = LocalContext::parse(r#"{"@context": {"speed": "https://example.org/speed"}}"#).unwrap();
    contexts.serve("vehicle.jsonld", ContextAnswer::document(&vehicle)).unwrap();
    let client = client(&contexts);
    let loader = client.context_loader().build();
    let context = Context::from(contexts.reference("vehicle.jsonld").unwrap());
    let active = ContextProcessor::try_new().unwrap().process(&context, &loader).await.unwrap();
    let speed: AttributeName = "speed".parse().unwrap();
    assert_eq!(active.expand(&speed).unwrap().as_str(), "https://example.org/speed");
    let [download] = <[_; 1]>::try_from(contexts.received()).unwrap();
    assert_eq!(download.method(), Method::GET);
    assert_eq!(download.uri(), "http://contexts.test/fleet/vehicle.jsonld");
}

#[tokio::test]
async fn a_loader_refuses_a_remote_context_served_as_html_for_its_media_type() {
    let contexts = fleet();
    let page = UncheckedAnswer::builder()
        .status(StatusCode::OK)
        .media_type("text/html".parse::<MediaTypeBuf>().unwrap())
        .body("<html></html>")
        .build();
    contexts.serve("page", ContextAnswer::unchecked(page)).unwrap();
    let client = client(&contexts);
    let reference = contexts.reference("page").unwrap();
    let error = client.context_loader().build().load(reference.as_iri().unwrap()).await.unwrap_err();
    assert!(
        matches!(&error, ContextLoadError::MediaType { found: Some(found) } if found.as_str() == "text/html"),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_loader_refuses_a_remote_context_nothing_is_served_at_with_its_status() {
    let contexts = fleet();
    let client = client(&contexts);
    let reference = contexts.reference("missing.jsonld").unwrap();
    let error = client.context_loader().build().load(reference.as_iri().unwrap()).await.unwrap_err();
    assert!(matches!(error, ContextLoadError::Status { status: StatusCode::NOT_FOUND }), "{error:?}");
    assert_eq!(contexts.downloads("missing.jsonld").unwrap(), 1);
}
