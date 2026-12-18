use crate::{LINKED, NORMALIZED, REGISTRATIONS, SIMPLIFIED, delivered, envelope, message, refused, scripted::scripted, spawn};
use ngsi_ld::{
    model::{DocumentError, DocumentErrorKind, Lossless, MemberError},
    mqtt::{ReceiveError, Receiver},
    subscription::ReadErrorKind,
};
use pretty_assertions::assert_eq;

#[tokio::test]
async fn a_payload_that_is_not_utf8_is_refused_and_the_next_message_is_read() {
    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport).entities(Lossless::Normalized);
    let _serving = spawn(serving);
    script.deliver(message(vec![0xff, 0xfe]));
    script.deliver(message(envelope(LINKED, NORMALIZED)));
    let error = refused(&mut notifications).await;
    assert!(matches!(error, ReceiveError::Payload(_)), "{error:?}");
    assert_eq!(error.to_string(), "the payload of the message is not UTF-8 text");
    assert_eq!(delivered(&mut notifications).await.notification().data().len(), 1);
}

#[tokio::test]
async fn a_payload_that_is_not_an_mqtt_notification_message_is_refused() {
    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport).entities(Lossless::Normalized);
    let _serving = spawn(serving);
    for payload in [
        NORMALIZED.to_owned(),
        format!(r#"{{"body":{NORMALIZED}}}"#),
        envelope(r#"{"Content-Type":"application/geo+json"}"#, NORMALIZED),
        envelope(r#"{"Content-Type":"text/plain"}"#, NORMALIZED),
        "not json".to_owned(),
    ] {
        script.deliver(message(payload.clone()));
        let error = refused(&mut notifications).await;
        assert!(matches!(error, ReceiveError::Delivery(_)), "{payload}: {error:?}");
    }
}

#[tokio::test]
async fn a_body_that_is_not_a_notification_of_the_kind_read_is_refused_with_the_error_of_its_reader() {
    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport).entities(Lossless::Normalized);
    let _serving = spawn(serving);
    script.deliver(message(envelope(LINKED, SIMPLIFIED)));
    let ReceiveError::Notification(DocumentError { path, kind, .. }) = refused(&mut notifications).await else {
        panic!("expected the error of the notification")
    };
    assert_eq!(path.to_string(), "data.0");
    let ReadErrorKind::Entity { source } = kind else {
        panic!("expected the error of a notified entity, found {kind:?}")
    };
    assert_eq!(source.path.to_string(), "speed");
    assert!(matches!(source.kind, DocumentErrorKind::Member(MemberError::NotAnObject)), "{:?}", source.kind);
}

#[tokio::test]
async fn a_body_that_is_not_a_context_source_notification_is_refused_with_the_error_of_its_reader() {
    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport).registrations();
    let _serving = spawn(serving);
    script.deliver(message(envelope(LINKED, NORMALIZED)));
    let error = refused(&mut notifications).await;
    assert!(matches!(error, ReceiveError::CSourceNotification(_)), "{error:?}");
    script.deliver(message(envelope(LINKED, REGISTRATIONS)));
    assert_eq!(delivered(&mut notifications).await.notification().data().len(), 1);
}
