//! Receives the notifications a broker sends: one change to a vehicle in the normalized, concise and simplified forms,
//! a deleted attribute and the deleted vehicle, and the notifications of a context source registered and removed.
//!
//! Run it with `NGSI_LD_BROKER_URL=http://localhost:9090/ngsi-ld/v1/ NGSI_LD_CALLBACK_HOST=host.docker.internal cargo run --features notification-receiver --example notifications_live`.

use anyhow::Context;
use iri_rs::iri;
use ngsi_ld::{
    client::{Client, ReqwestTransport},
    model::{Entity, EntityFragment, EntityId, Lossless, Output, Representation},
    receiver::{Delivered, Listener, ListenerError, Notifications, Serving},
    registration::{CSourceRegistration, RegistrationInfo, TriggerReason},
    subscription::{Endpoint, Notification, NotificationParams, NotificationTrigger, Subscription},
};
use std::{
    env,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    slice,
    time::Duration,
};
use tokio::{task::JoinHandle, time};
use url::Url;

/// Every interface, on a port the system chooses, so the broker reaches the listeners from its container.
const EVERY_INTERFACE: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0);

/// The notification endpoint under which the broker reaches a listener, the task serving it, and its notifications.
type Listening<N> = (Endpoint, JoinHandle<Result<(), ListenerError>>, Notifications<N>);

/// Binds a listener on every interface, reads its notifications with `read` and serves it on a task of its own, under
/// the notification endpoint on `host`.
fn listen<N>(host: &str, read: impl FnOnce(Listener) -> (Serving, Notifications<N>)) -> anyhow::Result<Listening<N>> {
    let listener = Listener::bind(EVERY_INTERFACE)?;
    let mut uri = listener.url().clone();
    uri.set_host(Some(host))?;
    let endpoint = Endpoint::builder(uri).build()?;
    let (serving, notifications) = read(listener);
    Ok((endpoint, tokio::spawn(serving), notifications))
}

/// Waits for the next notification, for at most ten seconds.
async fn next<N: Send>(notifications: &mut Notifications<N>) -> anyhow::Result<Delivered<N>> {
    let received = time::timeout(Duration::from_secs(10), notifications.next())
        .await
        .context("no notification within ten seconds")?
        .context("the listener stopped")?;
    Ok(received?)
}

/// Prints what each vehicle of a notification in `form` reports: a deleted vehicle carries only `deletedAt`, and a
/// deleted attribute is the NGSI-LD Null.
fn report(form: &str, delivered: &Delivered<Notification<Vec<Entity<Output>>>>) {
    let notification = delivered.notification();
    println!("{form} notification at {}:", notification.notified_at());
    for vehicle in notification.data() {
        if let Some(deleted_at) = &vehicle.output.deleted_at
            && vehicle.attributes.is_empty()
        {
            println!("  {} was deleted at {deleted_at}", vehicle.id);
            continue;
        }
        for (name, instances) in &vehicle.attributes {
            for instance in instances {
                if instance.is_deleted() {
                    println!("  {} lost {name}", vehicle.id);
                } else {
                    println!("  {} has {name} = {}", vehicle.id, instance.render(Lossless::Concise));
                }
            }
        }
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let base_url: Url = env::var("NGSI_LD_BROKER_URL")
        .context("set NGSI_LD_BROKER_URL to a broker's API root")?
        .parse()?;
    let host = env::var("NGSI_LD_CALLBACK_HOST").context("set NGSI_LD_CALLBACK_HOST to the host under which the broker reaches this machine")?;
    let client = Client::builder().base_url(base_url).transport(ReqwestTransport::try_default()?).build()?;

    let (normalized_endpoint, normalized_serving, mut normalized) = listen(&host, |listener| listener.entities(Lossless::Normalized))?;
    let (concise_endpoint, concise_serving, mut concise) = listen(&host, |listener| listener.entities(Lossless::Concise))?;
    let (simplified_endpoint, simplified_serving, mut simplified) = listen(&host, Listener::simplified)?;
    let (sources_endpoint, sources_serving, mut sources) = listen(&host, Listener::registrations)?;

    let id = EntityId::from(iri!("urn:ngsi-ld:Vehicle:N4001"));
    client.entities().batch_delete(slice::from_ref(&id)).send().await?;

    // The normalized subscription also hears about deletions; the other two only about changed attributes.
    let forms = [
        (
            normalized_endpoint,
            Representation::Normalized,
            &[
                NotificationTrigger::AttributeUpdated,
                NotificationTrigger::AttributeDeleted,
                NotificationTrigger::EntityDeleted,
            ][..],
        ),
        (concise_endpoint, Representation::Concise, &[NotificationTrigger::AttributeUpdated][..]),
        (simplified_endpoint, Representation::Simplified, &[NotificationTrigger::AttributeUpdated][..]),
    ];
    let mut subscriptions = Vec::new();
    for (endpoint, representation, triggers) in forms {
        let subscription = Subscription::builder()
            .entities(["Vehicle"])
            .notification_triggers(triggers.iter().copied())
            .notification(NotificationParams::builder(endpoint).format(representation).build()?)
            .build()?;
        let created = client.subscriptions().create(&subscription).send().await?;
        subscriptions.push(created.id().context("the broker named no subscription in the Location of its answer")?);
    }

    let vehicle = Entity::builder()
        .id(iri!("urn:ngsi-ld:Vehicle:N4001"))
        .entity_type("Vehicle")
        .property("speed", 30)
        .relationship("isParked", iri!("urn:ngsi-ld:OffStreetParking:Downtown1"))
        .build()?;
    client.entities().create(&vehicle).send().await?;
    let moving = EntityFragment::builder().property("speed", 55).build()?;
    client.entities().update_attributes(&id, &moving).send().await?;
    let delivered = next(&mut normalized).await?;
    report("normalized", &delivered);
    if let Some(context) = delivered.delivery().context() {
        println!("  its terms are compacted with {context}");
    }
    report("concise", &next(&mut concise).await?);
    let delivered = next(&mut simplified).await?;
    println!("simplified notification at {}:", delivered.notification().notified_at());
    for vehicle in delivered.notification().data() {
        println!("  {}", vehicle.render());
    }

    let parked = "isParked".parse()?;
    client.entities().delete_attribute(&id, &parked).send().await?;
    report("normalized", &next(&mut normalized).await?);
    client.entities().delete(&id).send().await?;
    report("normalized", &next(&mut normalized).await?);

    let watch = Subscription::registration_builder()
        .entities(["Truck"])
        .notification(NotificationParams::builder(sources_endpoint).build()?)
        .build()?;
    let created = client.registration_subscriptions().create(&watch).send().await?;
    let watch_id = created.id().context("the broker named no subscription in the Location of its answer")?;
    // Nobody listens at the source's endpoint, and nothing queries trucks while it is registered.
    let source = CSourceRegistration::builder("http://depot.example:1026")
        .information([RegistrationInfo::builder().entities(["Truck"]).build()?])
        .build()?;
    let registered = client.registrations().register(&source).send().await?;
    let source_id = registered.id().context("the broker named no registration in the Location of its answer")?;
    client.registrations().delete(&source_id).send().await?;
    for _ in 0..2 {
        let delivered = next(&mut sources).await?;
        let notification = delivered.notification();
        let reason = notification.trigger_reason();
        for registration in notification.data() {
            match reason {
                TriggerReason::NewlyMatching | TriggerReason::Updated => {
                    println!("{reason}: {} is served at {}", registration.id(), registration.endpoint());
                }
                TriggerReason::NoLongerMatching => println!("{reason}: {} is no longer served", registration.id()),
                other => println!("{other}: {}", registration.id()),
            }
        }
    }

    client.registration_subscriptions().delete(&watch_id).send().await?;
    for subscription in &subscriptions {
        client.subscriptions().delete(subscription).send().await?;
    }
    client.entities().batch_delete(slice::from_ref(&id)).send().await?;

    // Dropping the notifications stops each listener.
    drop((normalized, concise, simplified, sources));
    for serving in [normalized_serving, concise_serving, simplified_serving, sources_serving] {
        serving.await??;
    }
    Ok(())
}
