//! Walks over every vehicle on pages that overlap, and deletes vehicles behind the walk, which would make one that goes
//! from page to page skip others.
//!
//! Run it with `NGSI_LD_BROKER_URL=http://localhost:9090/ngsi-ld/v1/ cargo run --example overlapping_pages`.

use anyhow::Context;
use iri_rs::iri;
use ngsi_ld::{
    client::{Client, ClientError, ReqwestTransport},
    model::{Entity, EntityId},
};
use std::{env, time::Duration};
use tokio::time::sleep;
use url::Url;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let base_url: Url = env::var("NGSI_LD_BROKER_URL")
        .context("set NGSI_LD_BROKER_URL to a broker's API root")?
        .parse()?;
    let client = Client::builder().base_url(base_url).transport(ReqwestTransport::try_default()?).build()?;

    let ids = [
        iri!("urn:ngsi-ld:Vehicle:W3001"),
        iri!("urn:ngsi-ld:Vehicle:W3002"),
        iri!("urn:ngsi-ld:Vehicle:W3003"),
        iri!("urn:ngsi-ld:Vehicle:W3004"),
        iri!("urn:ngsi-ld:Vehicle:W3005"),
        iri!("urn:ngsi-ld:Vehicle:W3006"),
        iri!("urn:ngsi-ld:Vehicle:W3007"),
        iri!("urn:ngsi-ld:Vehicle:W3008"),
    ]
    .map(EntityId::from);
    client.entities().batch_delete(&ids).send().await?;
    for (id, speed) in ids.iter().zip([20, 40, 60, 80, 100, 120, 140, 160]) {
        let vehicle = Entity::builder().id(id.clone()).entity_type("Vehicle").property("speed", speed).build()?;
        client.entities().create(&vehicle).send().await?;
    }
    println!("created {} vehicles", ids.len());

    let mut pages = client.entities().query_simplified().entity_type("Vehicle").limit(4).overlapping_pages()?;
    let mut number = 0;
    let mut attempts = 3;
    while let Some(page) = pages.next().await {
        let page = match page {
            Ok(page) => page,
            Err(ClientError::Transport(error)) if attempts > 0 => {
                println!("asking for the page again: {error}");
                attempts -= 1;
                sleep(Duration::from_secs(1)).await;
                pages.resume();
                continue;
            }
            Err(error) => return Err(error.into()),
        };
        number += 1;
        println!("page {number}:");
        for vehicle in page.items() {
            println!("  {}", vehicle.render());
        }
        if number == 1 {
            client.entities().batch_delete(&ids[..3]).send().await?;
            println!("deleted the first three vehicles");
        }
    }
    println!("no further vehicle");

    client.entities().batch_delete(&ids).send().await?;
    println!("deleted the vehicles");
    Ok(())
}
