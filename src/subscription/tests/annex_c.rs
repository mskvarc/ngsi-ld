//! The subscription of Annex C.4 as ETSI publishes it, and its corrected copy, read as a request and written back.

use crate::{
    model::{Input, Representation},
    subscription::{EntitySubscription, Subscription, reader::read_subscription},
};
use jstrict::{Print, Value as Json};
use pretty_assertions::assert_eq;

/// Reads a subscription a client sends.
fn read(text: &str) -> Subscription<Input> {
    read_subscription::<Input, EntitySubscription>(text).unwrap()
}

#[test]
fn the_annex_subscription_reads_with_its_latitude_of_100_degrees() {
    let subscription = read(include_str!("../../../tests/golden/etsi/Subscription_C.4.json"));
    assert_eq!(
        subscription.geo_q().map(|query| query.render().to_string()).as_deref(),
        Some(r#"{"georel":"near;maxDistance==2000","geometry":"Point","coordinates":[-1,100]}"#)
    );
}

#[test]
fn the_corrected_copy_of_the_annex_subscription_reads_and_writes_back_unchanged() {
    let text = include_str!("../../../tests/golden/etsi-corrected/subscription-c4.json");
    let subscription = read(text);
    assert_eq!(subscription.entities()[0].selector_type().to_string(), "Vehicle");
    assert_eq!(subscription.watched_attributes()[0].as_ref(), "speed");
    assert_eq!(subscription.q().map(ToString::to_string).as_deref(), Some("speed>50"));
    assert_eq!(
        subscription.geo_q().map(|query| query.render().to_string()).as_deref(),
        Some(r#"{"georel":"near;maxDistance==2000","geometry":"Point","coordinates":[100,-1]}"#)
    );
    assert_eq!(subscription.notification().format(), Some(Representation::Simplified));
    assert_eq!(subscription.render().to_string(), text.parse::<Json>().unwrap().compact_print().to_string());
}
