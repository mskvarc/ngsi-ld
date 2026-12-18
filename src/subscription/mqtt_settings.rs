//! The settings of the MQTT notification binding that the `notifierInfo` of an endpoint carries (NGSI-LD clause 7.2,
//! Table 7.2-1).

use crate::model::KeyValuePair;
use std::str::FromStr;

/// The key of the `notifierInfo` pair naming the quality of service of the notifications (Table 7.2-1).
const QOS: &str = "MQTT-QoS";

/// The key of the `notifierInfo` pair naming the MQTT version the notifications are published with (Table 7.2-1).
const VERSION: &str = "MQTT-Version";

/// The quality of service of an MQTT message: how often it may arrive.
///
/// NGSI-LD clause 7.2 names the three levels of MQTT, which the `MQTT-QoS` pair of an endpoint's `notifierInfo` writes
/// as `0`, `1` and `2` (Table 7.2-1). A broker publishes the notifications of an endpoint without one at most once,
/// the [`Default`].
///
/// The enum is exhaustive: MQTT defines no other level.
///
/// ```
/// use ngsi_ld::subscription::MqttQos;
///
/// assert_eq!(MqttQos::AtLeastOnce.to_string(), "1");
/// assert_eq!("2".parse::<MqttQos>()?, MqttQos::ExactlyOnce);
/// assert_eq!(MqttQos::default(), MqttQos::AtMostOnce);
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, strum::Display, strum::EnumString, strum::IntoStaticStr)]
pub enum MqttQos {
    /// `0`: at most once; the message may be lost.
    #[default]
    #[strum(serialize = "0")]
    AtMostOnce,
    /// `1`: at least once; the message may arrive more than once.
    #[strum(serialize = "1")]
    AtLeastOnce,
    /// `2`: exactly once.
    #[strum(serialize = "2")]
    ExactlyOnce,
}

/// The version of MQTT a broker publishes notifications with.
///
/// NGSI-LD clause 7.2 supports MQTT 3.1.1 and MQTT 5.0, which the `MQTT-Version` pair of an endpoint's `notifierInfo`
/// writes as `mqtt3.1.1` and `mqtt5.0` (Table 7.2-1). A broker publishes the notifications of an endpoint without one
/// over MQTT 5.0, the [`Default`].
///
/// The enum is exhaustive: Table 7.2-1 closes the set.
///
/// ```
/// use ngsi_ld::subscription::MqttVersion;
///
/// assert_eq!(MqttVersion::V3_1_1.to_string(), "mqtt3.1.1");
/// assert_eq!("mqtt5.0".parse::<MqttVersion>()?, MqttVersion::V5_0);
/// assert_eq!(MqttVersion::default(), MqttVersion::V5_0);
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, strum::Display, strum::EnumString, strum::IntoStaticStr)]
pub enum MqttVersion {
    /// `mqtt3.1.1`: MQTT 3.1.1.
    #[strum(serialize = "mqtt3.1.1")]
    V3_1_1,
    /// `mqtt5.0`: MQTT 5.0.
    #[default]
    #[strum(serialize = "mqtt5.0")]
    V5_0,
}

/// Why an MQTT setting of an endpoint's `notifierInfo` cannot be read: its value is none of those the MQTT
/// notification binding defines (NGSI-LD Table 7.2-1), or it is given more than once.
///
/// The enum is `#[non_exhaustive]`: a setting the specification adds brings its own variant.
#[derive(Debug, Clone, PartialEq, Eq, Hash, thiserror::Error)]
#[non_exhaustive]
pub enum MqttSettingError {
    /// The `MQTT-QoS` pair is not `0`, `1` or `2`.
    #[error("the MQTT-QoS setting {found} is not 0, 1 or 2")]
    Qos {
        /// The value of the pair.
        found: String,
    },
    /// The `MQTT-Version` pair is neither `mqtt3.1.1` nor `mqtt5.0`.
    #[error("the MQTT-Version setting {found} is neither mqtt3.1.1 nor mqtt5.0")]
    Version {
        /// The value of the pair.
        found: String,
    },
    /// `notifierInfo` holds more than one `MQTT-QoS` pair.
    #[error("the MQTT-QoS setting is given more than once")]
    RepeatedQos,
    /// `notifierInfo` holds more than one `MQTT-Version` pair.
    #[error("the MQTT-Version setting is given more than once")]
    RepeatedVersion,
}

/// Sets the `MQTT-QoS` pair of `pairs` to `qos`, in place of any pair of that key.
pub(super) fn set_qos(pairs: &mut Vec<KeyValuePair>, qos: MqttQos) {
    set(pairs, QOS, qos.into());
}

/// Sets the `MQTT-Version` pair of `pairs` to `version`, in place of any pair of that key.
pub(super) fn set_version(pairs: &mut Vec<KeyValuePair>, version: MqttVersion) {
    set(pairs, VERSION, version.into());
}

/// The quality of service the `MQTT-QoS` pair of `pairs` names, at most once without one.
pub(super) fn qos(pairs: &[KeyValuePair]) -> Result<MqttQos, MqttSettingError> {
    setting(pairs, QOS, |found| MqttSettingError::Qos { found }, MqttSettingError::RepeatedQos)
}

/// The MQTT version the `MQTT-Version` pair of `pairs` names, MQTT 5.0 without one.
pub(super) fn version(pairs: &[KeyValuePair]) -> Result<MqttVersion, MqttSettingError> {
    setting(pairs, VERSION, |found| MqttSettingError::Version { found }, MqttSettingError::RepeatedVersion)
}

/// The errors of the MQTT settings of `pairs`, in the order of Table 7.2-1.
pub(super) fn errors(pairs: &[KeyValuePair]) -> impl Iterator<Item = MqttSettingError> {
    [qos(pairs).err(), version(pairs).err()].into_iter().flatten()
}

/// Replaces every pair of `pairs` whose key is `key` with one pair of `key` and `value`, last.
fn set(pairs: &mut Vec<KeyValuePair>, key: &str, value: &'static str) {
    pairs.retain(|pair| pair.key() != key);
    pairs.push(KeyValuePair::new(key, value));
}

/// The setting the pair of `pairs` whose key is `key` names, the default of the setting without one; `invalid` is the
/// error of a value that names none, and `repeated` the error of a key given more than once.
fn setting<S: FromStr + Default>(
    pairs: &[KeyValuePair],
    key: &str,
    invalid: fn(String) -> MqttSettingError,
    repeated: MqttSettingError,
) -> Result<S, MqttSettingError> {
    let mut settings = pairs.iter().filter(|pair| pair.key() == key);
    match (settings.next(), settings.next()) {
        (None, None | Some(_)) => Ok(S::default()),
        (Some(pair), None) => pair.value().parse().map_err(|_| invalid(pair.value().to_owned())),
        (Some(_), Some(_)) => Err(repeated),
    }
}
