//! Serves the trucks of a depot as a static context source registered with a broker: a script on a socket answers the
//! requests the broker forwards to it, and the broker merges the depot's trucks with the one it holds itself.
//!
//! Run it with `NGSI_LD_BROKER_URL=http://localhost:9090/ngsi-ld/v1/ NGSI_LD_CALLBACK_HOST=host.docker.internal cargo run --features scripted-server --example static_source_live`.

use anyhow::Context;
use iri_rs::iri;
use ngsi_ld::{
    client::{Client, ReqwestTransport},
    http::{
        Page,
        operation::{QueryEntities, RetrieveSourceIdentity},
    },
    model::{ContextSourceIdentity, DateTime, Entity, Lossless, Representation, UrlDraft},
    query::SelectorType,
    registration::{CSourceRegistration, RegistrationInfo},
    scripted::{Answer, Calls, Expectation, Script, Server},
};
use std::{
    env,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    slice,
    sync::Arc,
};
use url::Url;

/// Every interface, on a port the system chooses, so the broker reaches the source from its container.
const EVERY_INTERFACE: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0);

/// Prints the trucks a query of the broker returns.
async fn list_trucks(client: &Client<ReqwestTransport>) -> anyhow::Result<()> {
    let page = client.entities().query().entity_type("Truck").send().await?;
    for truck in page.items() {
        println!("  {}", truck.render(Representation::Concise));
    }
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let base_url: Url = env::var("NGSI_LD_BROKER_URL")
        .context("set NGSI_LD_BROKER_URL to a broker's API root")?
        .parse()?;
    let host = env::var("NGSI_LD_CALLBACK_HOST").context("set NGSI_LD_CALLBACK_HOST to the host under which the broker reaches this machine")?;
    let client = Client::builder().base_url(base_url).transport(ReqwestTransport::try_default()?).build()?;

    let on_the_road = Entity::builder()
        .id(iri!("urn:ngsi-ld:Truck:road-1"))
        .entity_type("Truck")
        .property("load", 20)
        .property("status", "driving")
        .build()?;
    client.entities().batch_delete(slice::from_ref(&on_the_road.id)).send().await?;
    client.entities().create(&on_the_road).send().await?;
    println!("the broker holds {}", on_the_road.id);

    let identity = ContextSourceIdentity::builder()
        .id(iri!("urn:ngsi-ld:ContextSource:depot"))
        .alias("depot".parse()?)
        .uptime("PT0S".parse()?)
        .time_at(DateTime::now())
        .build();
    let depot = Page::builder()
        .items([
            Entity::output_builder()
                .id(iri!("urn:ngsi-ld:Truck:depot-2"))
                .entity_type("Truck")
                .property("load", 12)
                .property("status", "loading")
                .build()?,
            Entity::output_builder()
                .id(iri!("urn:ngsi-ld:Truck:depot-3"))
                .entity_type("Truck")
                .property("load", 0)
                .property("status", "idle")
                .build()?,
        ])
        .build();
    let trucks: SelectorType = "Truck".parse()?;
    let query = QueryEntities::builder().entity_type(&trucks).format(Lossless::Normalized).build();
    let server = Server::bind(EVERY_INTERFACE)?;
    let script = Arc::new(
        Script::builder()
            .endpoint(server.endpoint()?)
            .expectation(Expectation::of(&RetrieveSourceIdentity).answer(Answer::outcome(identity)).calls(Calls::Any))
            .expectation(Expectation::of(&query).answer(Answer::outcome(depot)))
            .build()?,
    );
    // The endpoint is the source's apiRoot, which the broker puts before `/ngsi-ld/v1/` (clause 6.2), so it is written
    // without a trailing `/`.
    let endpoint = format!("http://{host}:{}", server.local_addr().port());
    let serving = tokio::spawn(server.serve([Arc::clone(&script)])?);
    let source = CSourceRegistration::builder(UrlDraft::verbatim(&endpoint))
        .registration_name("depot trucks")
        .information([RegistrationInfo::builder().entities(["Truck"]).build()?])
        .build()?;
    let created = client.registrations().register(&source).send().await?;
    let id = created.id().context("the broker named no registration in the Location of its answer")?;
    println!("registered the depot at {endpoint} as {id}");

    println!("the trucks the broker returns:");
    let listed = list_trucks(&client).await;

    client.registrations().delete(&id).send().await?;
    println!("deleted {id}");
    client.entities().batch_delete(slice::from_ref(&on_the_road.id)).send().await?;
    listed?;
    serving.abort();

    match script.verify() {
        Ok(()) => println!("the depot answered every request the broker forwarded"),
        Err(unmet) => {
            println!("the depot reports {unmet}");
            for expectation in unmet.expectations() {
                println!("  it was not asked {} {}", expectation.method(), expectation.uri());
            }
            for request in unmet.requests() {
                println!("  it expects no {} {}", request.method(), request.uri());
            }
        }
    }
    Ok(())
}
