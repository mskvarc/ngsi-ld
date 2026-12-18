//! Notifications received by `mqtt::Receiver` over MQTT (clause 7): a receiver subscribes through its transport, reads
//! each kind of notification a message carries with the message and the metadata of its payload, yields the error of a
//! message it cannot read and goes on, receives however slowly its notifications are taken, and stops once its
//! notifications are dropped or its transport fails. The transports over `rumqttc` are run against a scripted MQTT server.

use bytes::Bytes;
use ngsi_ld::{
    mqtt::{Delivered, Message, Notifications, ReceiveError, Receiver, Serving, SubscribeError, TopicFilter, TopicName, Transport},
    subscription::MqttQos,
};
use std::{fmt::Debug, time::Duration};
use tokio::{task::JoinHandle, time::timeout};

/// How long a test waits for what it expects.
const PATIENCE: Duration = Duration::from_secs(5);

/// A notification of one vehicle, in the normalized representation.
const NORMALIZED: &str = r#"{"id":"urn:ngsi-ld:Notification:1","type":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":[{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle","speed":{"type":"Property","value":80}}]}"#;

/// A notification of one vehicle, in the simplified representation.
const SIMPLIFIED: &str = r#"{"id":"urn:ngsi-ld:Notification:1","type":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":[{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle","speed":80}]}"#;

/// A notification of one vehicle whose `pick` kept only its speed, in the normalized representation.
const PROJECTED: &str = r#"{"id":"urn:ngsi-ld:Notification:1","type":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":[{"speed":{"type":"Property","value":80}}]}"#;

/// A notification of one vehicle whose `pick` kept only its speed, in the simplified representation.
const PROJECTED_SIMPLIFIED: &str = r#"{"id":"urn:ngsi-ld:Notification:1","type":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":[{"speed":80}]}"#;

/// A context source notification of one registration.
const REGISTRATIONS: &str = r#"{"id":"urn:ngsi-ld:Notification:2","type":"ContextSourceNotification","subscriptionId":"urn:ngsi-ld:Subscription:registrations","notifiedAt":"2024-05-01T10:00:00Z","triggerReason":"newlyMatching","data":[{"id":"urn:ngsi-ld:ContextSourceRegistration:csr1","type":"ContextSourceRegistration","information":[{"entities":[{"type":"Vehicle"}]}],"endpoint":"http://my.csource.org:1026/"}]}"#;

/// The metadata of an `application/json` notification whose `@context` a `Link` names.
const LINKED: &str = r#"{"Content-Type":"application/json","Link":"<https://example.org/context.jsonld>; rel=\"http://www.w3.org/ns/json-ld#context\"; type=\"application/ld+json\""}"#;

/// The metadata of an `application/ld+json` notification.
const LD_JSON: &str = r#"{"Content-Type":"application/ld+json"}"#;

/// The MQTT notification message of `body` with the metadata `metadata` (clause 7.2).
fn envelope(metadata: &str, body: &str) -> String {
    format!(r#"{{"metadata":{metadata},"body":{body}}}"#)
}

/// The topic `topic`.
fn topic(topic: &str) -> TopicName {
    topic.parse().unwrap()
}

/// The topic filter `filter`.
fn filter(filter: &str) -> TopicFilter {
    filter.parse().unwrap()
}

/// A message published to `fleet/vehicles` at most once, carrying `payload`.
fn message(payload: impl Into<Bytes>) -> Message {
    Message::builder(topic("fleet/vehicles"), payload).qos(MqttQos::AtMostOnce).build()
}

/// Subscribes `receiver` to `filter` at `qos` at most, within the patience of the tests.
async fn subscribe<T: Transport>(receiver: &mut Receiver<T>, filter: &str, qos: MqttQos) -> Result<MqttQos, SubscribeError<T::Error>> {
    timeout(PATIENCE, receiver.subscribe(&self::filter(filter), qos)).await.unwrap()
}

/// Runs `serving` in its own task.
fn spawn<E: Send + 'static>(serving: Serving<E>) -> JoinHandle<Result<(), E>> {
    tokio::spawn(serving)
}

/// The next item `notifications` yield, within the patience of the tests.
async fn next<N: Send>(notifications: &mut Notifications<N>) -> Option<Result<Delivered<N>, ReceiveError>> {
    timeout(PATIENCE, notifications.next()).await.unwrap()
}

/// The next notification `notifications` yield, which must be one the receiver read.
async fn delivered<N: Send>(notifications: &mut Notifications<N>) -> Delivered<N> {
    next(notifications).await.unwrap().unwrap()
}

/// The next item `notifications` yield, which must be the error of a message the receiver could not read.
async fn refused<N: Send + Debug>(notifications: &mut Notifications<N>) -> ReceiveError {
    next(notifications).await.unwrap().unwrap_err()
}

/// A transport the test scripts: the grants of its subscriptions, and the messages it delivers or the failure of its
/// connection, as the test sends them.
#[path = "mqtt/scripted.rs"]
mod scripted;

/// Each kind of notification a receiver reads, with the message that carried it and the metadata of its payload.
#[path = "mqtt/reading.rs"]
mod reading;

/// The messages a receiver cannot read: yielded as their error, the receiver going on with the next.
#[path = "mqtt/refusing.rs"]
mod refusing;

/// Subscribing through the transport: the quality of service granted, a refusal, a failure.
#[path = "mqtt/subscribing.rs"]
mod subscribing;

/// The serving future: its end once the notifications are dropped or the transport fails, and its receiving while the
/// notifications are not taken.
#[path = "mqtt/serving.rs"]
mod serving;

/// Notifications compacted against the `@context` a subscription names for them, read under its active context.
#[cfg(feature = "linked-data")]
#[path = "mqtt/user_contexts.rs"]
mod user_contexts;

/// A scripted MQTT server, speaking MQTT 5.0 or MQTT 3.1.1 to one client with the packet codec of `rumqttc`.
#[cfg(feature = "rumqttc")]
#[path = "mqtt/server.rs"]
mod server;

/// The transport over the MQTT 5.0 client of `rumqttc`, against the scripted server.
#[cfg(feature = "rumqttc")]
#[path = "mqtt/rumqttc_v5.rs"]
mod rumqttc_v5;

/// The transport over the MQTT 3.1.1 client of `rumqttc`, against the scripted server.
#[cfg(feature = "rumqttc")]
#[path = "mqtt/rumqttc_v311.rs"]
mod rumqttc_v311;
