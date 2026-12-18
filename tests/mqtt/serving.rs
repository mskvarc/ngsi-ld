use crate::{
    LINKED,
    NORMALIZED,
    PATIENCE,
    delivered,
    envelope,
    message,
    next,
    scripted::{Broken, Script, scripted},
    spawn,
};
use ngsi_ld::{model::Lossless, mqtt::Receiver};
use pretty_assertions::assert_eq;
use std::time::Duration;
use tokio::time::{sleep, timeout};

/// Waits until the transport of `script` was asked for a message `expected` times, within the patience of the tests.
async fn asked(script: &Script, expected: usize) {
    timeout(PATIENCE, async {
        while script.receives() < expected {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn serving_completes_once_the_notifications_are_dropped() {
    let (transport, _script) = scripted([]);
    let (serving, notifications) = Receiver::new(transport).entities(Lossless::Normalized);
    let serving = spawn(serving);
    drop(notifications);
    assert_eq!(timeout(PATIENCE, serving).await.unwrap().unwrap(), Ok(()));
}

#[tokio::test]
async fn serving_completes_with_the_error_of_the_transport_and_the_notifications_end_after_those_queued() {
    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport).entities(Lossless::Normalized);
    let serving = spawn(serving);
    script.deliver(message(envelope(LINKED, NORMALIZED)));
    script.fail();
    assert_eq!(timeout(PATIENCE, serving).await.unwrap().unwrap(), Err(Broken));
    assert_eq!(delivered(&mut notifications).await.notification().data().len(), 1);
    assert!(next(&mut notifications).await.is_none());
}

#[tokio::test]
async fn the_notifications_end_once_the_serving_future_is_dropped() {
    let (transport, _script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport).entities(Lossless::Normalized);
    drop(serving);
    assert!(next(&mut notifications).await.is_none());
}

#[tokio::test]
async fn a_receiver_goes_on_receiving_while_its_notifications_are_not_taken() {
    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport).entities(Lossless::Normalized);
    let _serving = spawn(serving);
    for _ in 0..100 {
        script.deliver(message(envelope(LINKED, NORMALIZED)));
    }
    asked(&script, 101).await;
    for _ in 0..100 {
        delivered(&mut notifications).await;
    }
}
