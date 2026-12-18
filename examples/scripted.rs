//! Tests client code against a scripted broker: a script of the requests the code sends and the answers a broker gives
//! them, a `Client` sending through the script with no socket, and the report of what the script received.
//!
//! Run it with `cargo run --features scripted --example scripted`.

use iri_rs::{IriRefBuf, iri};
use ngsi_ld::{
    client::Client,
    http::{
        CreateOutcome,
        Endpoint,
        Page,
        headers::OptionalHeader,
        operation::{CreateEntity, QueryEntities, RetrieveEntity},
    },
    model::{Entity, EntityId, ErrorType, Lossless, ProblemDetails, Representation},
    query::SelectorType,
    scripted::{Answer, Calls, Expectation, Script},
};
use url::Url;

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let root = Url::parse("http://broker.test/ngsi-ld/v1/")?;
    let vehicle = Entity::builder()
        .id(iri!("urn:ngsi-ld:Vehicle:A4567"))
        .entity_type("Vehicle")
        .property("brandName", "Mercedes")
        .property("speed", 80)
        .build()?;
    let create = CreateEntity::builder().entity(&vehicle).build();
    let created = CreateOutcome::Created {
        location: OptionalHeader::Valid(IriRefBuf::new("/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567".to_owned())?),
    };

    let vehicles: SelectorType = "Vehicle".parse()?;
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let stored = Entity::output_builder()
        .id(iri!("urn:ngsi-ld:Vehicle:A4567"))
        .entity_type("Vehicle")
        .property("brandName", "Mercedes")
        .property("speed", 80)
        .build()?;
    let page = Page::builder().items([stored]).total(1).build();

    let missing = EntityId::from(iri!("urn:ngsi-ld:Vehicle:B9211"));
    let retrieve = RetrieveEntity::builder().id(&missing).format(Lossless::Normalized).build();
    let not_found = ProblemDetails::builder()
        .error_type(ErrorType::ResourceNotFound)
        .title("Resource not found")
        .detail("urn:ngsi-ld:Vehicle:B9211")
        .build();

    let script = Script::builder()
        .endpoint(Endpoint::builder().base_url(root.clone()).build()?)
        .expectation(Expectation::of(&create).answer(Answer::outcome(created)).calls(Calls::Exactly(1)))
        .expectation(Expectation::of(&query).answer(Answer::outcome(page)))
        .expectation(Expectation::of(&retrieve).answer(Answer::problem(not_found)))
        .build()?;
    let client = Client::builder().base_url(root).transport(&script).build()?;

    let outcome = client.entities().create(&vehicle).send().await?;
    println!("created: {outcome:?}");
    let found = client.entities().query().entity_type("Vehicle").send().await?;
    for vehicle in found.items() {
        println!("found {}", vehicle.render(Representation::Concise));
    }
    match client.entities().retrieve(&missing).send().await {
        Ok(retrieved) => println!("retrieved {}", retrieved.into_body().render(Representation::Concise)),
        Err(error) => match error.error_type() {
            Some(problem) => println!("retrieving {missing} failed with {problem}"),
            None => println!("retrieving {missing} failed: {error}"),
        },
    }
    script.verify()?;
    println!("the script received every request it expects, as often as it expects it");

    // No expectation matches a query of trucks: the script answers it with an OperationNotSupported problem and
    // reports it.
    match client.entities().query().entity_type("Truck").send().await {
        Ok(trucks) => println!("found {} trucks", trucks.items().len()),
        Err(error) => match error.error_type() {
            Some(problem) => println!("querying trucks failed with {problem}"),
            None => println!("querying trucks failed: {error}"),
        },
    }
    match script.verify() {
        Ok(()) => println!("the script received every request it expects"),
        Err(unmet) => {
            println!("the script reports {unmet}");
            for request in unmet.requests() {
                println!("  it expects no {} {}", request.method(), request.uri());
            }
        }
    }
    Ok(())
}
