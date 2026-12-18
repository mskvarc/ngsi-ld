use crate::{LD_JSON, delivered, envelope, message, refused, scripted::scripted, spawn};
use ngsi_ld::{
    linked_data::{ActiveContext, ContextProcessor},
    model::{Attribute, Context, ContextEntry, DocumentError, InlineContext, Lossless, MemberError, TaggedString, Value},
    mqtt::{ReceiveError, Receiver},
    subscription::ReadErrorKind,
};
use pretty_assertions::assert_eq;

/// The active context of the inline `@context` `json`.
async fn active(json: &str) -> ActiveContext {
    let context = Context::Single(ContextEntry::Inline(json.parse::<InlineContext>().unwrap()));
    ContextProcessor::try_new().unwrap().process_offline(&context).await.unwrap()
}

/// A notification of a vehicle whose one attribute, `a`, is `attribute`, its types named by the alias `t`.
fn aliased(attribute: &str) -> String {
    format!(
        r#"{{"id":"urn:ngsi-ld:Notification:1","t":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":[{{"id":"urn:ngsi-ld:Vehicle:A4567","t":"Vehicle","a":{attribute}}}]}}"#
    )
}

#[tokio::test]
async fn a_receiver_with_an_active_context_reads_each_notification_under_it() {
    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport)
        .active_context(active(r#"{"t": "@type", "@language": "de"}"#).await)
        .entities(Lossless::Normalized);
    let _serving = spawn(serving);
    script.deliver(message(envelope(LD_JSON, &aliased(r#"{"t":"Property","value":"Mercedes"}"#))));
    let delivered = delivered(&mut notifications).await;
    let Attribute::Property(brand) = delivered.notification().data()[0].attribute(&"a".parse().unwrap()).unwrap().first() else {
        panic!("expected a Property")
    };
    assert_eq!(brand.value(), &Value::from(TaggedString::new("Mercedes", "de".parse().unwrap())));
}

#[tokio::test]
async fn values_the_core_term_cannot_hold_are_refused_with_the_error_of_the_notification() {
    let (transport, script) = scripted([]);
    let (serving, mut notifications) = Receiver::new(transport)
        .active_context(active(r#"{"t": "@type", "vals": "https://uri.etsi.org/ngsi-ld/hasValueList"}"#).await)
        .entities(Lossless::Normalized);
    let _serving = spawn(serving);
    script.deliver(message(envelope(LD_JSON, &aliased(r#"{"t":"ListProperty","vals":[1,2]}"#))));
    let ReceiveError::Notification(DocumentError { path, kind, .. }) = refused(&mut notifications).await else {
        panic!("expected the error of the notification")
    };
    assert!(matches!(kind, ReadErrorKind::Member(MemberError::ContainerMismatch)), "{kind:?}");
    assert_eq!(path.to_string(), "data.0.a.vals");
}
