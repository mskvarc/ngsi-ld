use crate::{
    filter,
    scripted::{Broken, scripted},
    subscribe,
};
use ngsi_ld::{
    mqtt::{Receiver, SubscribeError},
    subscription::MqttQos,
};
use pretty_assertions::assert_eq;

#[tokio::test]
async fn a_subscription_returns_the_quality_of_service_the_server_granted() {
    let (transport, script) = scripted([Ok(Some(MqttQos::AtLeastOnce)), Ok(Some(MqttQos::ExactlyOnce))]);
    let mut receiver = Receiver::new(transport);
    assert_eq!(subscribe(&mut receiver, "fleet/#", MqttQos::ExactlyOnce).await.unwrap(), MqttQos::AtLeastOnce);
    assert_eq!(
        subscribe(&mut receiver, "depots/+/vehicles", MqttQos::ExactlyOnce).await.unwrap(),
        MqttQos::ExactlyOnce
    );
    assert_eq!(
        script.subscriptions(),
        [(filter("fleet/#"), MqttQos::ExactlyOnce), (filter("depots/+/vehicles"), MqttQos::ExactlyOnce)]
    );
}

#[tokio::test]
async fn a_subscription_the_server_refused_is_an_error_naming_its_filter() {
    let (transport, _script) = scripted([Ok(None)]);
    let mut receiver = Receiver::new(transport);
    let error = subscribe(&mut receiver, "fleet/#", MqttQos::AtMostOnce).await.unwrap_err();
    let SubscribeError::Refused { filter: refused } = &error else {
        panic!("expected a refusal, found {error:?}")
    };
    assert_eq!(refused, &filter("fleet/#"));
    assert_eq!(error.to_string(), "the MQTT server refused the subscription to fleet/#");
}

#[tokio::test]
async fn a_subscription_the_transport_could_not_make_is_its_error() {
    let (transport, _script) = scripted([Err(Broken)]);
    let mut receiver = Receiver::new(transport);
    let error = subscribe(&mut receiver, "fleet/#", MqttQos::AtMostOnce).await.unwrap_err();
    assert!(matches!(error, SubscribeError::Transport(Broken)), "{error:?}");
}
