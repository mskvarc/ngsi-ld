use crate::fixtures::{ROOT, endpoint, location, returned_vehicle, vehicle, vehicles};
use ngsi_ld::{
    client::Client,
    http::{
        CreateOutcome,
        Page,
        operation::{CreateEntity, QueryEntities},
    },
    model::{Entity, Lossless, Output},
    scripted::{Answer, Calls, Expectation, Script},
};
use pretty_assertions::assert_eq;
use url::Url;

#[tokio::test]
async fn a_client_over_a_script_creates_an_entity_at_the_scripted_location() {
    let vehicle = vehicle();
    let create = CreateEntity::builder().entity(&vehicle).build();
    let created = || CreateOutcome::Created {
        location: location("/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567"),
    };
    let script = Script::builder()
        .endpoint(endpoint())
        .expectation(Expectation::of(&create).answer(Answer::outcome(created())))
        .build()
        .unwrap();
    let client = Client::builder().base_url(Url::parse(ROOT).unwrap()).transport(&script).build().unwrap();
    assert_eq!(client.entities().create(&vehicle).send().await.unwrap(), created());
    script.verify().unwrap();
}

/// The first page of the vehicles, linking the next page.
fn first_page() -> Page<Entity<Output>> {
    Page::builder()
        .items([
            returned_vehicle("urn:ngsi-ld:Vehicle:A4567", 80),
            returned_vehicle("urn:ngsi-ld:Vehicle:B9211", 95),
        ])
        .total(3)
        .next(Url::parse("http://broker.test/ngsi-ld/v1/entities?type=Vehicle&offset=2").unwrap())
        .build()
}

#[tokio::test]
async fn a_client_over_a_script_pages_through_the_next_link_a_second_expectation_answers() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let linking = first_page();
    let following = linking.next_page().unwrap();
    let last_page = Page::builder().items([returned_vehicle("urn:ngsi-ld:Vehicle:C1234", 60)]).total(3).build();
    let script = Script::builder()
        .endpoint(endpoint())
        // The request for the next page also selects the vehicles, so the query answers once and leaves it to the
        // expectation of the link.
        .expectation(Expectation::of(&query).answer(Answer::outcome(first_page())).calls(Calls::Exactly(1)))
        .expectation(Expectation::of(&following).answer(Answer::outcome(last_page)))
        .build()
        .unwrap();
    let client = Client::builder().base_url(Url::parse(ROOT).unwrap()).transport(&script).build().unwrap();
    let first = client.entities().query().entity_type("Vehicle").send().await.unwrap();
    let vehicles = client.pages(first).try_collect().await.unwrap();
    let ids: Vec<&str> = vehicles.iter().map(|vehicle| vehicle.id.as_str()).collect();
    assert_eq!(ids, ["urn:ngsi-ld:Vehicle:A4567", "urn:ngsi-ld:Vehicle:B9211", "urn:ngsi-ld:Vehicle:C1234"]);
    script.verify().unwrap();
}
