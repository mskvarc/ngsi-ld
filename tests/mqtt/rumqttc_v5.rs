use crate::{
    LINKED,
    NORMALIZED,
    PATIENCE,
    delivered,
    envelope,
    filter,
    next,
    server::{Connection, Server, V5},
    spawn,
    subscribe,
};
use ngsi_ld::{
    model::{KeyValuePair, Lossless},
    mqtt::{Receiver, RumqttcV5Transport, SubscribeError},
    subscription::MqttQos,
};
use pretty_assertions::assert_eq;
use rumqttc::v5::{
    MqttOptions,
    mqttbytes::{
        QoS,
        v5::{ConnAck, ConnectReturnCode, Filter, Packet, PubRel, Publish, PublishProperties, SubAck, Subscribe, SubscribeReasonCode},
    },
};
use std::{error::Error, time::Duration};
use tokio::time::timeout;

/// A receiver over the MQTT 5.0 client of `rumqttc`, connecting to `server`.
fn receiver(server: &Server) -> Receiver<RumqttcV5Transport> {
    Receiver::new(RumqttcV5Transport::new(MqttOptions::new("fleet-receiver", "127.0.0.1", server.port())))
}

/// Accepts the connection of the client, and acknowledges it.
async fn connected(server: &Server) -> Connection<V5> {
    let mut connection = server.accept::<V5>().await;
    let Packet::Connect(..) = connection.read().await else {
        panic!("expected the client to connect")
    };
    connection
        .write([Packet::ConnAck(ConnAck {
            session_present: false,
            code: ConnectReturnCode::Success,
            properties: None,
        })])
        .await;
    connection
}

/// The next packet of `connection`, which must be a subscription.
async fn subscription(connection: &mut Connection<V5>) -> Subscribe {
    let Packet::Subscribe(subscribe) = connection.read().await else {
        panic!("expected a subscription")
    };
    subscribe
}

/// The acknowledgement of the subscription `subscribe` with `code`.
fn acknowledgement(subscribe: &Subscribe, code: SubscribeReasonCode) -> Packet {
    Packet::SubAck(SubAck {
        pkid: subscribe.pkid,
        return_codes: vec![code],
        properties: None,
    })
}

/// A message of `topic` carrying a notification, published at `qos` with the packet identifier `packet`.
fn notification(topic: &str, qos: QoS, packet: u16) -> Publish {
    let mut publish = Publish::new(topic, qos, envelope(LINKED, NORMALIZED), None);
    publish.pkid = packet;
    publish
}

#[tokio::test]
async fn messages_are_received_with_their_quality_of_service_retain_flag_and_user_properties_and_acknowledged() {
    let server = Server::bind().await;
    let mut receiver = receiver(&server);
    let script = tokio::spawn(async move {
        let mut connection = connected(&server).await;
        let subscribe = subscription(&mut connection).await;
        // A message of a subscription made before arrives ahead of the acknowledgement.
        let early = notification("fleet/early", QoS::AtMostOnce, 0);
        connection
            .write([
                Packet::Publish(early),
                acknowledgement(&subscribe, SubscribeReasonCode::Success(QoS::ExactlyOnce)),
            ])
            .await;
        let mut retained = notification("fleet/vehicles/A4567", QoS::AtLeastOnce, 1);
        retained.retain = true;
        retained.properties = Some(PublishProperties {
            user_properties: vec![("origin".to_owned(), "fleet".to_owned()), ("origin".to_owned(), "depot".to_owned())],
            ..PublishProperties::default()
        });
        connection.write([Packet::Publish(retained)]).await;
        let Packet::PubAck(acknowledged) = connection.read().await else {
            panic!("expected the message published at least once to be acknowledged")
        };
        assert_eq!(acknowledged.pkid, 1);
        connection
            .write([Packet::Publish(notification("fleet/vehicles/B9211", QoS::ExactlyOnce, 2))])
            .await;
        let Packet::PubRec(receipt) = connection.read().await else {
            panic!("expected the message published exactly once to be received")
        };
        assert_eq!(receipt.pkid, 2);
        connection.write([Packet::PubRel(PubRel::new(2, None))]).await;
        let Packet::PubComp(completed) = connection.read().await else {
            panic!("expected the message published exactly once to be completed")
        };
        assert_eq!(completed.pkid, 2);
        (subscribe, connection)
    });

    assert_eq!(subscribe(&mut receiver, "fleet/#", MqttQos::ExactlyOnce).await.unwrap(), MqttQos::ExactlyOnce);
    let (serving, mut notifications) = receiver.entities(Lossless::Normalized);
    let _serving = spawn(serving);

    let early = delivered(&mut notifications).await;
    assert_eq!(early.message().topic().to_string(), "fleet/early");
    assert_eq!(early.message().qos(), MqttQos::AtMostOnce);
    assert!(!early.message().is_retained());
    assert_eq!(early.message().user_properties(), []);
    let retained = delivered(&mut notifications).await;
    assert_eq!(retained.message().topic().to_string(), "fleet/vehicles/A4567");
    assert_eq!(retained.message().qos(), MqttQos::AtLeastOnce);
    assert!(retained.message().is_retained());
    assert_eq!(
        retained.message().user_properties(),
        [KeyValuePair::new("origin", "fleet"), KeyValuePair::new("origin", "depot")]
    );
    assert_eq!(retained.notification().data().len(), 1);
    let exactly_once = delivered(&mut notifications).await;
    assert_eq!(exactly_once.message().qos(), MqttQos::ExactlyOnce);

    let (subscribe, _connection) = timeout(PATIENCE, script).await.unwrap().unwrap();
    let [Filter { path, qos, .. }] = subscribe.filters.as_slice() else {
        panic!("expected one filter, found {:?}", subscribe.filters)
    };
    assert_eq!((path.as_str(), *qos), ("fleet/#", QoS::ExactlyOnce));
}

#[tokio::test]
async fn the_server_may_grant_a_lower_quality_of_service_or_refuse_a_subscription() {
    let server = Server::bind().await;
    let mut receiver = receiver(&server);
    let script = tokio::spawn(async move {
        let mut connection = connected(&server).await;
        let subscribe = subscription(&mut connection).await;
        connection
            .write([acknowledgement(&subscribe, SubscribeReasonCode::Success(QoS::AtMostOnce))])
            .await;
        let subscribe = subscription(&mut connection).await;
        connection.write([acknowledgement(&subscribe, SubscribeReasonCode::NotAuthorized)]).await;
        connection
    });
    assert_eq!(subscribe(&mut receiver, "fleet/#", MqttQos::ExactlyOnce).await.unwrap(), MqttQos::AtMostOnce);
    let error = subscribe(&mut receiver, "depots/#", MqttQos::AtLeastOnce).await.unwrap_err();
    assert!(
        matches!(&error, SubscribeError::Refused { filter: refused } if refused == &filter("depots/#")),
        "{error:?}"
    );
    timeout(PATIENCE, script).await.unwrap().unwrap();
}

#[tokio::test]
async fn a_server_that_cannot_be_reached_is_the_error_of_the_subscription() {
    let server = Server::bind().await;
    let mut receiver = receiver(&server);
    drop(server);
    let error = subscribe(&mut receiver, "fleet/#", MqttQos::AtMostOnce).await.unwrap_err();
    let SubscribeError::Transport(transport) = &error else {
        panic!("expected the error of the transport, found {error:?}")
    };
    assert_eq!(transport.to_string(), "the connection to the MQTT server failed");
    assert!(transport.source().is_some());
}

#[tokio::test]
async fn serving_completes_with_the_error_of_the_transport_once_the_server_closes_the_connection() {
    let server = Server::bind().await;
    let mut receiver = receiver(&server);
    let script = tokio::spawn(async move {
        let mut connection = connected(&server).await;
        let subscribe = subscription(&mut connection).await;
        connection
            .write([acknowledgement(&subscribe, SubscribeReasonCode::Success(QoS::AtLeastOnce))])
            .await;
        connection
            .write([Packet::Publish(notification("fleet/vehicles/A4567", QoS::AtLeastOnce, 1))])
            .await;
        // The connection closes once the client acknowledged the message, so the client read it before the close.
        let Packet::PubAck(_) = connection.read().await else {
            panic!("expected the message to be acknowledged")
        };
    });
    subscribe(&mut receiver, "fleet/#", MqttQos::AtLeastOnce).await.unwrap();
    let (serving, mut notifications) = receiver.entities(Lossless::Normalized);
    let serving = spawn(serving);
    timeout(PATIENCE, script).await.unwrap().unwrap();
    let error = timeout(PATIENCE, serving).await.unwrap().unwrap().unwrap_err();
    assert_eq!(error.to_string(), "the connection to the MQTT server failed");
    assert_eq!(delivered(&mut notifications).await.notification().data().len(), 1);
    assert!(next(&mut notifications).await.is_none());
}

#[tokio::test]
async fn a_subscription_given_up_before_it_was_sent_leaves_its_acknowledgement_to_itself() {
    let server = Server::bind().await;
    let mut receiver = receiver(&server);
    let script = tokio::spawn(async move {
        // The first connection is never acknowledged, so the first subscription waits to be sent until it is given up.
        let mut first = server.accept::<V5>().await;
        let Packet::Connect(..) = first.read().await else {
            panic!("expected the client to connect")
        };
        let mut second = connected(&server).await;
        // The acknowledgement of the given-up subscription may reach the client before it sends the next one.
        let given_up = subscription(&mut second).await;
        second.write([acknowledgement(&given_up, SubscribeReasonCode::Success(QoS::AtMostOnce))]).await;
        let wanted = subscription(&mut second).await;
        second.write([acknowledgement(&wanted, SubscribeReasonCode::Success(QoS::ExactlyOnce))]).await;
        (given_up, wanted, first, second)
    });
    let given_up = filter("fleet/given-up");
    let giving_up = timeout(Duration::from_millis(200), receiver.subscribe(&given_up, MqttQos::AtMostOnce));
    assert!(giving_up.await.is_err());
    assert_eq!(
        subscribe(&mut receiver, "fleet/wanted", MqttQos::ExactlyOnce).await.unwrap(),
        MqttQos::ExactlyOnce
    );
    let (given_up, wanted, _first, _second) = timeout(PATIENCE, script).await.unwrap().unwrap();
    assert_eq!(given_up.filters[0].path, "fleet/given-up");
    assert_eq!(wanted.filters[0].path, "fleet/wanted");
}

#[tokio::test]
async fn a_subscription_whose_connection_failed_is_not_sent_on_the_next_connection() {
    let server = Server::bind().await;
    let mut receiver = receiver(&server);
    let script = tokio::spawn(async move {
        // The first connection closes before it is acknowledged.
        let mut first = server.accept::<V5>().await;
        let Packet::Connect(..) = first.read().await else {
            panic!("expected the client to connect")
        };
        drop(first);
        let mut second = connected(&server).await;
        let retried = subscription(&mut second).await;
        second.write([acknowledgement(&retried, SubscribeReasonCode::Success(QoS::AtLeastOnce))]).await;
        (retried, second)
    });
    let error = subscribe(&mut receiver, "fleet/failed", MqttQos::AtMostOnce).await.unwrap_err();
    assert!(matches!(error, SubscribeError::Transport(_)), "{error:?}");
    assert_eq!(
        subscribe(&mut receiver, "fleet/retried", MqttQos::AtLeastOnce).await.unwrap(),
        MqttQos::AtLeastOnce
    );
    let (retried, _second) = timeout(PATIENCE, script).await.unwrap().unwrap();
    assert_eq!(retried.filters[0].path, "fleet/retried");
}
