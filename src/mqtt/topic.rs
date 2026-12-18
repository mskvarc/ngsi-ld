//! Topic names and topic filters (MQTT 3.1.1 and MQTT 5.0, section 4.7).

use std::str::{self, Utf8Error};

/// The longest topic, in bytes: MQTT writes a topic as a string of at most 65535 bytes.
const MAX_LENGTH: usize = 65_535;

/// The character that separates the levels of a topic.
const SEPARATOR: char = '/';

/// The wildcard matching any number of levels, as the last level of a filter.
const MULTI_LEVEL: char = '#';

/// The wildcard matching one level.
const SINGLE_LEVEL: char = '+';

/// Why text is not a topic name or a topic filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TopicError {
    /// The topic is empty.
    #[error("a topic holds at least one character")]
    Empty,
    /// The topic is longer than 65535 bytes.
    #[error("a topic holds at most 65535 bytes")]
    TooLong,
    /// The topic holds the null character.
    #[error("a topic cannot hold the null character")]
    NullCharacter,
    /// The bytes of the topic are not UTF-8 text.
    #[error("a topic is UTF-8 text")]
    NotUtf8(#[source] Utf8Error),
    /// A topic name holds a wildcard.
    #[error("a topic name cannot hold the wildcards + and #")]
    Wildcard,
    /// A wildcard of a topic filter shares its level with other characters, or `#` is not the last level.
    #[error("a wildcard of a topic filter fills a whole level, and # only the last one")]
    MisplacedWildcard,
}

/// Checks what every topic is: UTF-8 text of 1 to 65535 bytes without the null character.
fn validate_topic(topic: &str) -> Result<(), TopicError> {
    if topic.is_empty() {
        return Err(TopicError::Empty);
    }
    if topic.len() > MAX_LENGTH {
        return Err(TopicError::TooLong);
    }
    if topic.contains('\0') {
        return Err(TopicError::NullCharacter);
    }
    Ok(())
}

/// Checks a topic name: a topic without wildcards.
fn validate_name(name: &str) -> Result<(), TopicError> {
    validate_topic(name)?;
    if name.contains([MULTI_LEVEL, SINGLE_LEVEL]) {
        return Err(TopicError::Wildcard);
    }
    Ok(())
}

/// Checks a topic filter: a topic whose wildcards each fill a level, `#` only the last one.
fn validate_filter(filter: &str) -> Result<(), TopicError> {
    validate_topic(filter)?;
    let mut levels = filter.split(SEPARATOR).peekable();
    while let Some(level) = levels.next() {
        // Both wildcards are one byte long, so a level of one byte that holds one is that wildcard alone.
        let shared = level.contains([MULTI_LEVEL, SINGLE_LEVEL]) && level.len() > 1;
        let before_last = level.starts_with(MULTI_LEVEL) && levels.peek().is_some();
        if shared || before_last {
            return Err(TopicError::MisplacedWildcard);
        }
    }
    Ok(())
}

/// The topic an MQTT message is published to.
///
/// A topic name (MQTT section 4.7) is UTF-8 text of 1 to 65535 bytes, without the null character or the wildcards `+`
/// and `#`; `/` separates its levels. The path of an MQTT endpoint URI names the topic a broker publishes the
/// notifications of a subscription to (NGSI-LD clause 7.2).
///
/// ```
/// use ngsi_ld::mqtt::TopicName;
///
/// let topic: TopicName = "fleet/vehicles".parse()?;
/// assert_eq!(topic.to_string(), "fleet/vehicles");
/// assert!("fleet/+".parse::<TopicName>().is_err());
/// assert_eq!(TopicName::from_utf8(b"fleet/vehicles")?, topic);
/// # Ok::<(), anyhow::Error>(())
/// ```
#[nutype::nutype(
    validate(with = validate_name, error = TopicError),
    derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Display, AsRef, FromStr, TryFrom)
)]
pub struct TopicName(String);

impl TopicName {
    /// The topic name the bytes `bytes` spell, as a packet carries it.
    ///
    /// # Errors
    ///
    /// Returns [`TopicError::NotUtf8`] when the bytes are not UTF-8 text, and the error of
    /// [`try_new`](TopicName::try_new) when the text is not a topic name.
    pub fn from_utf8(bytes: &[u8]) -> Result<TopicName, TopicError> {
        str::from_utf8(bytes).map_err(TopicError::NotUtf8)?.parse()
    }
}

/// The topics a subscription receives the messages of.
///
/// A topic filter (MQTT section 4.7) is a topic whose levels may be wildcards: `+` matches one level, and `#`, as the
/// last level, any number of levels, the level before it included. A wildcard fills its level alone.
///
/// ```
/// use ngsi_ld::mqtt::TopicFilter;
///
/// let filter: TopicFilter = "fleet/+/speed".parse()?;
/// assert_eq!(filter.to_string(), "fleet/+/speed");
/// assert!("fleet/#".parse::<TopicFilter>().is_ok());
/// assert!("fleet/#/speed".parse::<TopicFilter>().is_err());
/// assert!("fleet/vehicle+".parse::<TopicFilter>().is_err());
/// # Ok::<(), anyhow::Error>(())
/// ```
#[nutype::nutype(
    validate(with = validate_filter, error = TopicError),
    derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Display, AsRef, FromStr, TryFrom)
)]
pub struct TopicFilter(String);

#[cfg(test)]
mod tests;
