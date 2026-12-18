use crate::{
    LD_JSON,
    LINKED,
    NORMALIZED,
    PROJECTED,
    PROJECTED_SIMPLIFIED,
    REGISTRATIONS,
    SIMPLIFIED,
    delivered,
    envelope,
    message,
    scripted::scripted,
    spawn,
    topic,
};
use iri_rs::IriRefBuf;
use ngsi_ld::{
    model::{Entity, KeyValuePair, Lossless, NgsiLdMediaType, Output, Projected, SimplifiedEntity},
    mqtt::{Message, Receiver},
    registration::CSourceNotification,
    subscription::{MqttQos, Notification},
};
use pretty_assertions::assert_eq;

#[tokio::test]
async fn a_normalized_notification_is_read_with_the_message_that_carried_it_and_the_metadata_of_its_payload() {
    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport).entities(Lossless::Normalized);
    let _serving = spawn(serving);
    let metadata = r#"{"Content-Type":"application/json","Link":"<https://example.org/context.jsonld>; rel=\"http://www.w3.org/ns/json-ld#context\"; type=\"application/ld+json\"","X-Auth-Token":"secret"}"#;
    let carried = Message::builder(topic("fleet/vehicles/A4567"), envelope(metadata, NORMALIZED))
        .qos(MqttQos::ExactlyOnce)
        .retained()
        .user_property("origin", "fleet")
        .user_property("origin", "depot")
        .build();
    script.deliver(carried.clone());
    let delivered = delivered(&mut notifications).await;
    assert_eq!(delivered.message(), &carried);
    assert_eq!(delivered.message().topic().to_string(), "fleet/vehicles/A4567");
    assert_eq!(delivered.message().qos(), MqttQos::ExactlyOnce);
    assert!(delivered.message().is_retained());
    assert_eq!(
        delivered.message().user_properties(),
        [KeyValuePair::new("origin", "fleet"), KeyValuePair::new("origin", "depot")]
    );
    assert_eq!(delivered.envelope().content_type(), NgsiLdMediaType::Json);
    assert_eq!(
        delivered.envelope().context().unwrap(),
        Some(IriRefBuf::new("https://example.org/context.jsonld".to_owned()).unwrap())
    );
    assert_eq!(delivered.envelope().receiver_info("X-Auth-Token"), Some("secret"));
    let expected = Notification::<Vec<Entity<Output>>>::parse(NORMALIZED, Lossless::Normalized).unwrap();
    assert_eq!(delivered.into_notification(), expected);
}

#[tokio::test]
async fn an_ld_json_notification_carries_no_link() {
    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport).entities(Lossless::Normalized);
    let _serving = spawn(serving);
    script.deliver(message(envelope(LD_JSON, NORMALIZED)));
    let delivered = delivered(&mut notifications).await;
    assert_eq!(delivered.envelope().content_type(), NgsiLdMediaType::JsonLd);
    assert_eq!(delivered.envelope().context().unwrap(), None);
    assert_eq!(delivered.notification().data().len(), 1);
}

#[tokio::test]
async fn a_simplified_notification_is_read() {
    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport).simplified();
    let _serving = spawn(serving);
    script.deliver(message(envelope(LINKED, SIMPLIFIED)));
    let expected = Notification::<Vec<SimplifiedEntity>>::parse(SIMPLIFIED).unwrap();
    assert_eq!(delivered(&mut notifications).await.into_notification(), expected);
}

#[tokio::test]
async fn a_notification_whose_projection_removed_the_id_and_the_type_is_read_in_both_representations() {
    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport).projected(Lossless::Normalized);
    let _serving = spawn(serving);
    script.deliver(message(envelope(LINKED, PROJECTED)));
    let notification = delivered(&mut notifications).await.into_notification();
    assert_eq!(notification.data()[0].id, None);
    let expected = Notification::<Vec<Entity<Output, Projected>>>::parse(PROJECTED, Lossless::Normalized).unwrap();
    assert_eq!(notification, expected);

    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport).projected_simplified();
    let _serving = spawn(serving);
    script.deliver(message(envelope(LINKED, PROJECTED_SIMPLIFIED)));
    let notification = delivered(&mut notifications).await.into_notification();
    assert_eq!(notification.data()[0].id, None);
    let expected = Notification::<Vec<SimplifiedEntity<Projected>>>::parse(PROJECTED_SIMPLIFIED).unwrap();
    assert_eq!(notification, expected);
}

#[tokio::test]
async fn a_context_source_notification_is_read() {
    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport).registrations();
    let _serving = spawn(serving);
    script.deliver(message(envelope(LINKED, REGISTRATIONS)));
    let expected = CSourceNotification::parse(REGISTRATIONS).unwrap();
    assert_eq!(delivered(&mut notifications).await.into_notification(), expected);
}

#[tokio::test]
async fn notifications_are_yielded_in_the_order_their_messages_arrived() {
    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport).entities(Lossless::Normalized);
    let _serving = spawn(serving);
    let topics = ["fleet/vehicles/A4567", "fleet/vehicles/B9211", "fleet/depots/D1"];
    for name in topics {
        script.deliver(Message::builder(topic(name), envelope(LINKED, NORMALIZED)).qos(MqttQos::AtLeastOnce).build());
    }
    for name in topics {
        assert_eq!(delivered(&mut notifications).await.message().topic().to_string(), name);
    }
}
