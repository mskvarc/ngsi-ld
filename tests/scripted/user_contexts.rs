use crate::fixtures::{ROOT, endpoint, vehicle_id};
use http::StatusCode;
use iri_rs::{Iri, IriRefBuf};
use mediatype::MediaTypeBuf;
use ngsi_ld::{
    client::Client,
    http::operation::RetrieveEntity,
    linked_data::{ContextProcessor, RemoteContextLoader},
    model::{Attribute, Context, Entity, Lossless, Output, RawJson, TaggedString, Value},
    scripted::{Answer, Expectation, Script, UncheckedAnswer},
};
use pretty_assertions::assert_eq;
use std::{convert::Infallible, future};
use url::Url;

/// The URL of the fleet's `@context`.
const FLEET: &str = "https://example.org/fleet.jsonld";

/// Serves the fleet's `@context`, which sets German as the default language.
struct Fleet;

impl RemoteContextLoader for Fleet {
    type Error = Infallible;

    fn load(&self, _: Iri<&str>) -> impl Future<Output = Result<RawJson, Infallible>> + Send {
        future::ready(Ok(r#"{"@context": {"@language": "de"}}"#.parse::<RawJson>().unwrap()))
    }
}

/// A vehicle whose brand is a bare string: under a `@context` with a default language, a string in that language.
const VEHICLE: &str = r#"{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle","brand":{"type":"Property","value":"Mercedes"}}"#;

/// The value of the brand of `vehicle`.
fn brand(vehicle: &Entity<Output>) -> &Value {
    let Attribute::Property(brand) = vehicle.attribute(&"brand".parse().unwrap()).unwrap().first() else {
        panic!("expected the Property brand")
    };
    brand.value()
}

#[tokio::test]
async fn a_client_with_an_active_context_states_its_context_and_reads_the_answers_under_it() {
    let fleet = Context::from(IriRefBuf::new(FLEET.to_owned()).unwrap());
    let active = ContextProcessor::try_new().unwrap().process(&fleet, &Fleet).await.unwrap();
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let answer = UncheckedAnswer::builder()
        .status(StatusCode::OK)
        .media_type("application/json".parse::<MediaTypeBuf>().unwrap())
        .body(VEHICLE)
        .build();
    let script = Script::builder()
        // Clone: the script answers under the context the client states, and the test keeps it to compare.
        .endpoint(endpoint().with_context(fleet.clone()).unwrap())
        .expectation(Expectation::of(&retrieve).answer(Answer::unchecked(answer)))
        .build()
        .unwrap();
    let client = Client::builder().base_url(Url::parse(ROOT).unwrap()).transport(&script).build().unwrap();
    let reading = client.with_active_context(active).unwrap();
    assert_eq!(reading.endpoint().context(), Some(&fleet));
    let retrieved = reading.send(&retrieve).await.unwrap();
    assert_eq!(brand(retrieved.body()), &Value::from(TaggedString::new("Mercedes", "de".parse().unwrap())));
    // A client stating a `@context` of its own reads the answers as written again.
    // Clone: the derived client states the context, and the test keeps it.
    let retrieved = reading.with_context(fleet.clone()).unwrap().send(&retrieve).await.unwrap();
    assert_eq!(brand(retrieved.body()), &Value::from("Mercedes"));
    script.verify().unwrap();
}
