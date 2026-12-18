use crate::{
    LINKED,
    NORMALIZED,
    PATIENCE,
    delivered,
    envelope,
    filter,
    server::{Connection, Server, V311},
    spawn,
    subscribe,
};
use ngsi_ld::{
    model::Lossless,
    mqtt::{Receiver, RumqttcV311Transport, SubscribeError},
    subscription::MqttQos,
};
use pretty_assertions::assert_eq;
use rumqttc::{
    MqttOptions,
    mqttbytes::{
        QoS,
        v4::{ConnAck, ConnectReturnCode, Packet, Publish, SubAck, Subscribe, SubscribeFilter, SubscribeReasonCode},
    },
};
use tokio::time::timeout;

/// A receiver over the MQTT 3.1.1 client of `rumqttc`, connecting to `server`.
fn receiver(server: &Server) -> Receiver<RumqttcV311Transport> {
    Receiver::new(RumqttcV311Transport::new(MqttOptions::new("fleet-receiver", "127.0.0.1", server.port())))
}

/// Accepts the connection of the client, and acknowledges it.
async fn connected(server: &Server) -> Connection<V311> {
    let mut connection = server.accept::<V311>().await;
    let Packet::Connect(_) = connection.read().await else {
        panic!("expected the client to connect")
    };
    connection.write([Packet::ConnAck(ConnAck::new(ConnectReturnCode::Success, false))]).await;
    connection
}

/// The next packet of `connection`, which must be a subscription.
async fn subscription(connection: &mut Connection<V311>) -> Subscribe {
    let Packet::Subscribe(subscribe) = connection.read().await else {
        panic!("expected a subscription")
    };
    subscribe
}

#[tokio::test]
async fn messages_are_received_with_their_quality_of_service_and_retain_flag_and_no_user_properties_and_acknowledged() {
    let server = Server::bind().await;
    let mut receiver = receiver(&server);
    let script = tokio::spawn(async move {
        let mut connection = connected(&server).await;
        let subscribe = subscription(&mut connection).await;
        // A message of a subscription made before arrives ahead of the acknowledgement.
        let early = Publish::new("fleet/early", QoS::AtMostOnce, envelope(LINKED, NORMALIZED));
        connection
            .write([
                Packet::Publish(early),
                Packet::SubAck(SubAck::new(subscribe.pkid, vec![SubscribeReasonCode::Success(QoS::AtLeastOnce)])),
            ])
            .await;
        let mut retained = Publish::new("fleet/vehicles/A4567", QoS::AtLeastOnce, envelope(LINKED, NORMALIZED));
        retained.pkid = 1;
        retained.retain = true;
        connection.write([Packet::Publish(retained)]).await;
        let Packet::PubAck(acknowledged) = connection.read().await else {
            panic!("expected the message published at least once to be acknowledged")
        };
        assert_eq!(acknowledged.pkid, 1);
        (subscribe, connection)
    });

    assert_eq!(
        subscribe(&mut receiver, "fleet/+/A4567", MqttQos::ExactlyOnce).await.unwrap(),
        MqttQos::AtLeastOnce
    );
    let (serving, mut notifications) = receiver.entities(Lossless::Normalized);
    let _serving = spawn(serving);
    let early = delivered(&mut notifications).await;
    assert_eq!(early.message().topic().to_string(), "fleet/early");
    assert_eq!(early.message().qos(), MqttQos::AtMostOnce);
    assert!(!early.message().is_retained());
    let retained = delivered(&mut notifications).await;
    assert_eq!(retained.message().topic().to_string(), "fleet/vehicles/A4567");
    assert_eq!(retained.message().qos(), MqttQos::AtLeastOnce);
    assert!(retained.message().is_retained());
    assert_eq!(retained.message().user_properties(), []);
    assert_eq!(retained.notification().data().len(), 1);

    let (subscribe, _connection) = timeout(PATIENCE, script).await.unwrap().unwrap();
    assert_eq!(
        subscribe.filters,
        [SubscribeFilter {
            path: "fleet/+/A4567".to_owned(),
            qos: QoS::ExactlyOnce,
        }]
    );
}

#[tokio::test]
async fn a_subscription_the_server_refused_is_an_error() {
    let server = Server::bind().await;
    let mut receiver = receiver(&server);
    let script = tokio::spawn(async move {
        let mut connection = connected(&server).await;
        let subscribe = subscription(&mut connection).await;
        connection
            .write([Packet::SubAck(SubAck::new(subscribe.pkid, vec![SubscribeReasonCode::Failure]))])
            .await;
        connection
    });
    let error = subscribe(&mut receiver, "fleet/#", MqttQos::AtLeastOnce).await.unwrap_err();
    assert!(
        matches!(&error, SubscribeError::Refused { filter: refused } if refused == &filter("fleet/#")),
        "{error:?}"
    );
    timeout(PATIENCE, script).await.unwrap().unwrap();
}
