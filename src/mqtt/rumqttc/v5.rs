//! The MQTT 5.0 client of `rumqttc`.

use crate::{
    mqtt::{
        Message,
        TopicFilter,
        TopicName,
        Transport,
        rumqttc::{Cause, Client, Driver, REQUESTS, RumqttcError, Step},
    },
    subscription::MqttQos,
};
use rumqttc::v5::{
    AsyncClient,
    Event,
    EventLoop,
    MqttOptions,
    Request,
    mqttbytes::{
        QoS,
        v5::{Packet, Publish, SubscribeReasonCode},
    },
};

/// Receives the messages of an MQTT server with the MQTT 5.0 client of `rumqttc` (feature `rumqttc`).
///
/// [`new`](RumqttcV5Transport::new) takes the `rumqttc::v5::MqttOptions` of `rumqttc` 0.25 for the connection: the address of the server,
/// the client identifier, the credentials, the keep-alive, the largest packet, and TLS, which the `rumqttc-rustls` or
/// `rumqttc-native-tls` feature turns on for an `mqtts` endpoint (NGSI-LD clause 7.2). The transport connects once it is first used, and acknowledges
/// each message as `rumqttc` does; options asking for manual acknowledgements leave the messages unacknowledged.
/// After its connection failed, the [`Serving`](crate::mqtt::Serving) future of its receiver completes with the error,
/// and the subscriptions not acknowledged yet are dropped; a new receiver connects again. Dropping the transport closes
/// the connection without a DISCONNECT packet, so the server publishes the will message the options set, if any.
///
/// ```
/// use ngsi_ld::mqtt::{Receiver, RumqttcV5Transport};
/// use rumqttc::v5::MqttOptions;
///
/// let options = MqttOptions::new("fleet-receiver", "broker.example", 1883);
/// let receiver = Receiver::new(RumqttcV5Transport::new(options));
/// # let _ = receiver;
/// ```
#[derive(Debug)]
pub struct RumqttcV5Transport(Driver<V5>);

impl RumqttcV5Transport {
    /// The transport connecting with `options`.
    #[must_use]
    pub fn new(options: MqttOptions) -> RumqttcV5Transport {
        let (client, events) = AsyncClient::new(options, REQUESTS);
        RumqttcV5Transport(Driver::new(V5 { client, events }))
    }
}

impl Transport for RumqttcV5Transport {
    type Error = RumqttcError;

    async fn subscribe(&mut self, filter: &TopicFilter, qos: MqttQos) -> Result<Option<MqttQos>, RumqttcError> {
        self.0.subscribe(filter, qos).await
    }

    async fn receive(&mut self) -> Result<Message, RumqttcError> {
        self.0.receive().await
    }
}

/// The MQTT 5.0 client: what queues its requests, and its event loop.
#[derive(derive_more::Debug)]
struct V5 {
    /// What queues the requests of the client.
    client: AsyncClient,
    /// The event loop, which owns the connection.
    #[debug(skip)]
    events: EventLoop,
}

impl Client for V5 {
    type Publish = Publish;

    fn request(&self, filter: &TopicFilter, qos: MqttQos) -> Result<(), RumqttcError> {
        self.client
            .try_subscribe(filter.as_ref(), quality(qos))
            .map_err(|error| RumqttcError::new(Cause::V5Request(error)))
    }

    async fn step(&mut self) -> Result<Step<Publish>, RumqttcError> {
        let event = self.events.poll().await.map_err(|error| RumqttcError::new(Cause::V5Connection(error)))?;
        Ok(match event {
            Event::Incoming(packet) => incoming(packet),
            Event::Outgoing(outgoing) => Step::outgoing(&outgoing),
        })
    }

    fn forget_subscriptions(&mut self) {
        // Cleaning takes the requests still queued for the event loop back into its pending requests.
        self.events.clean();
        self.events.pending.retain(|request| !matches!(request, Request::Subscribe(_)));
    }

    fn message(publish: Publish) -> Result<Message, RumqttcError> {
        let topic = TopicName::from_utf8(&publish.topic).map_err(|error| RumqttcError::new(Cause::Topic(error)))?;
        let message = Message::builder(topic, publish.payload).qos(level(publish.qos));
        let message = if publish.retain { message.retained() } else { message };
        Ok(publish
            .properties
            .into_iter()
            .flat_map(|properties| properties.user_properties)
            .fold(message, |message, (key, value)| message.user_property(key, value))
            .build())
    }
}

/// What the packet `packet` the server sent brings.
fn incoming(packet: Packet) -> Step<Publish> {
    match packet {
        Packet::Publish(publish) => Step::Delivered(publish),
        Packet::SubAck(acknowledgement) => Step::Acknowledged {
            packet: acknowledgement.pkid,
            granted: acknowledgement.return_codes.first().copied().and_then(granted),
        },
        Packet::Auth(_)
        | Packet::Connect(..)
        | Packet::ConnAck(_)
        | Packet::PubAck(_)
        | Packet::PingReq(_)
        | Packet::PingResp(_)
        | Packet::Subscribe(_)
        | Packet::PubRec(_)
        | Packet::PubRel(_)
        | Packet::PubComp(_)
        | Packet::Unsubscribe(_)
        | Packet::UnsubAck(_)
        | Packet::Disconnect(_) => Step::Other,
    }
}

/// The quality of service the reason code `code` of an acknowledgement grants, none for a refusal.
const fn granted(code: SubscribeReasonCode) -> Option<MqttQos> {
    match code {
        SubscribeReasonCode::Success(qos) => Some(level(qos)),
        SubscribeReasonCode::Failure
        | SubscribeReasonCode::Unspecified
        | SubscribeReasonCode::ImplementationSpecific
        | SubscribeReasonCode::NotAuthorized
        | SubscribeReasonCode::TopicFilterInvalid
        | SubscribeReasonCode::PkidInUse
        | SubscribeReasonCode::QuotaExceeded
        | SubscribeReasonCode::SharedSubscriptionsNotSupported
        | SubscribeReasonCode::SubscriptionIdNotSupported
        | SubscribeReasonCode::WildcardSubscriptionsNotSupported => None,
    }
}

/// The quality of service `qos` is, as `rumqttc` writes it.
const fn quality(qos: MqttQos) -> QoS {
    match qos {
        MqttQos::AtMostOnce => QoS::AtMostOnce,
        MqttQos::AtLeastOnce => QoS::AtLeastOnce,
        MqttQos::ExactlyOnce => QoS::ExactlyOnce,
    }
}

/// The quality of service `rumqttc` read as `qos`.
const fn level(qos: QoS) -> MqttQos {
    match qos {
        QoS::AtMostOnce => MqttQos::AtMostOnce,
        QoS::AtLeastOnce => MqttQos::AtLeastOnce,
        QoS::ExactlyOnce => MqttQos::ExactlyOnce,
    }
}
