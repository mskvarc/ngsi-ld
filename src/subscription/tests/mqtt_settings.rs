//! The MQTT settings of an endpoint's `notifierInfo` (clause 7.2, Table 7.2-1).

use crate::{
    model::Input,
    subscription::{
        Endpoint,
        MqttQos,
        MqttSettingError,
        MqttVersion,
        Problem,
        tests::{problems, round_trip},
    },
};
use pretty_assertions::assert_eq;

/// A subscription of vehicles notified at the MQTT endpoint `fleet/vehicles`, whose `notifierInfo` holds `pairs`.
fn notified_over_mqtt(pairs: &str) -> String {
    format!(
        r#"{{"type":"Subscription","entities":[{{"type":"Vehicle"}}],"notification":{{"endpoint":{{"uri":"mqtt://broker.example/fleet/vehicles","notifierInfo":[{pairs}]}}}}}}"#
    )
}

#[test]
fn the_quality_of_service_is_written_as_0_1_and_2_and_read_back() {
    for (qos, token) in [(MqttQos::AtMostOnce, "0"), (MqttQos::AtLeastOnce, "1"), (MqttQos::ExactlyOnce, "2")] {
        assert_eq!(qos.to_string(), token);
        assert_eq!(token.parse::<MqttQos>(), Ok(qos));
    }
    for token in ["3", "-1", " 1", "one", ""] {
        assert!(token.parse::<MqttQos>().is_err(), "{token}");
    }
}

#[test]
fn the_version_is_written_as_mqtt3_1_1_and_mqtt5_0_and_read_back() {
    for (version, token) in [(MqttVersion::V3_1_1, "mqtt3.1.1"), (MqttVersion::V5_0, "mqtt5.0")] {
        assert_eq!(version.to_string(), token);
        assert_eq!(token.parse::<MqttVersion>(), Ok(version));
    }
    for token in ["mqtt5", "MQTT5.0", "mqtt3.1", "5.0", ""] {
        assert!(token.parse::<MqttVersion>().is_err(), "{token}");
    }
}

#[test]
fn the_typed_settings_write_the_pairs_of_table_7_2_1() {
    let endpoint = Endpoint::builder("mqtt://broker.example/fleet/vehicles")
        .mqtt_qos(MqttQos::ExactlyOnce)
        .mqtt_version(MqttVersion::V3_1_1)
        .build()
        .unwrap();
    insta::assert_snapshot!(
        endpoint.to_json().to_string(),
        @r#"{"uri":"mqtt://broker.example/fleet/vehicles","notifierInfo":[{"key":"MQTT-QoS","value":"2"},{"key":"MQTT-Version","value":"mqtt3.1.1"}]}"#
    );
    assert_eq!(endpoint.mqtt_qos(), Ok(MqttQos::ExactlyOnce));
    assert_eq!(endpoint.mqtt_version(), Ok(MqttVersion::V3_1_1));
}

#[test]
fn a_typed_setting_replaces_the_pairs_of_its_key_given_before_and_keeps_the_others() {
    let endpoint = Endpoint::builder("mqtt://broker.example/fleet/vehicles")
        .notifier_info("MQTT-QoS", "0")
        .notifier_info("X-Channel", "fleet")
        .notifier_info("MQTT-QoS", "1")
        .mqtt_qos(MqttQos::ExactlyOnce)
        .mqtt_version(MqttVersion::V5_0)
        .mqtt_version(MqttVersion::V3_1_1)
        .build()
        .unwrap();
    insta::assert_snapshot!(
        endpoint.to_json().to_string(),
        @r#"{"uri":"mqtt://broker.example/fleet/vehicles","notifierInfo":[{"key":"X-Channel","value":"fleet"},{"key":"MQTT-QoS","value":"2"},{"key":"MQTT-Version","value":"mqtt3.1.1"}]}"#
    );
}

#[test]
fn an_endpoint_without_mqtt_settings_reads_the_defaults_of_table_7_2_1() {
    let endpoint = Endpoint::builder("mqtt://broker.example/fleet/vehicles").build().unwrap();
    assert_eq!(endpoint.mqtt_qos(), Ok(MqttQos::AtMostOnce));
    assert_eq!(endpoint.mqtt_version(), Ok(MqttVersion::V5_0));
}

#[test]
fn the_settings_of_a_subscription_read_back_are_typed() {
    let subscription = round_trip::<Input>(&notified_over_mqtt(
        r#"{"key":"MQTT-QoS","value":"1"},{"key":"MQTT-Version","value":"mqtt3.1.1"}"#,
    ));
    let endpoint = subscription.notification().endpoint();
    assert_eq!(endpoint.mqtt_qos(), Ok(MqttQos::AtLeastOnce));
    assert_eq!(endpoint.mqtt_version(), Ok(MqttVersion::V3_1_1));
}

#[test]
fn a_setting_given_twice_in_a_subscription_read_back_is_an_error() {
    let subscription = round_trip::<Input>(&notified_over_mqtt(concat!(
        r#"{"key":"MQTT-QoS","value":"2"},{"key":"MQTT-QoS","value":"2"},"#,
        r#"{"key":"MQTT-Version","value":"mqtt5.0"},{"key":"MQTT-Version","value":"mqtt3.1.1"}"#
    )));
    let endpoint = subscription.notification().endpoint();
    assert_eq!(endpoint.mqtt_qos(), Err(MqttSettingError::RepeatedQos));
    assert_eq!(endpoint.mqtt_version(), Err(MqttSettingError::RepeatedVersion));
}

#[test]
fn the_builder_refuses_a_setting_table_7_2_1_does_not_list_or_given_twice() {
    let invalid = Endpoint::builder("mqtt://broker.example/fleet/vehicles")
        .notifier_info("MQTT-QoS", "3")
        .notifier_info("MQTT-Version", "mqtt4")
        .build();
    let expected = [
        Problem::MqttSetting {
            source: MqttSettingError::Qos { found: "3".to_owned() },
        },
        Problem::MqttSetting {
            source: MqttSettingError::Version { found: "mqtt4".to_owned() },
        },
    ];
    assert_eq!(problems(invalid), expected);
    let repeated = Endpoint::builder("mqtt://broker.example/fleet/vehicles")
        .mqtt_version(MqttVersion::V5_0)
        .notifier_info("MQTT-Version", "mqtt5.0")
        .build();
    let expected = [Problem::MqttSetting {
        source: MqttSettingError::RepeatedVersion,
    }];
    assert_eq!(problems(repeated), expected);
}

#[test]
fn a_setting_whose_value_table_7_2_1_does_not_list_is_an_error_kept_as_written() {
    let subscription = round_trip::<Input>(&notified_over_mqtt(r#"{"key":"MQTT-QoS","value":"3"},{"key":"MQTT-Version","value":"mqtt4"}"#));
    let endpoint = subscription.notification().endpoint();
    assert_eq!(endpoint.mqtt_qos(), Err(MqttSettingError::Qos { found: "3".to_owned() }));
    assert_eq!(endpoint.mqtt_version(), Err(MqttSettingError::Version { found: "mqtt4".to_owned() }));
    assert_eq!(endpoint.mqtt_qos().unwrap_err().to_string(), "the MQTT-QoS setting 3 is not 0, 1 or 2");
}
