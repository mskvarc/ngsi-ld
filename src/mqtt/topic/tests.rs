//! The topic names and topic filters of MQTT section 4.7.

use crate::mqtt::{TopicError, TopicFilter, TopicName};
use pretty_assertions::assert_eq;

#[test]
fn a_topic_name_of_any_levels_is_accepted_and_displayed_as_written() {
    for name in ["a", "fleet/vehicles", "/leading", "trailing/", "a//b", "$SYS/broker", "flotte/véhicules/日本"] {
        assert_eq!(name.parse::<TopicName>().map(|topic| topic.to_string()), Ok(name.to_owned()), "{name}");
    }
}

#[test]
fn an_empty_topic_is_refused() {
    assert_eq!("".parse::<TopicName>(), Err(TopicError::Empty));
    assert_eq!("".parse::<TopicFilter>(), Err(TopicError::Empty));
}

#[test]
fn a_topic_of_65535_bytes_is_accepted_and_one_byte_more_is_refused() {
    let longest = "a".repeat(65_535);
    assert!(longest.parse::<TopicName>().is_ok());
    assert!(longest.parse::<TopicFilter>().is_ok());
    let longer = "a".repeat(65_536);
    assert_eq!(longer.parse::<TopicName>(), Err(TopicError::TooLong));
    assert_eq!(longer.parse::<TopicFilter>(), Err(TopicError::TooLong));
}

#[test]
fn a_topic_with_the_null_character_is_refused() {
    assert_eq!("fleet\0vehicles".parse::<TopicName>(), Err(TopicError::NullCharacter));
    assert_eq!("fleet/\0".parse::<TopicFilter>(), Err(TopicError::NullCharacter));
}

#[test]
fn a_topic_name_with_a_wildcard_is_refused() {
    for name in ["#", "+", "fleet/#", "fleet/+/speed", "vehicle+", "a#b"] {
        assert_eq!(name.parse::<TopicName>(), Err(TopicError::Wildcard), "{name}");
    }
}

#[test]
fn a_topic_name_is_read_from_utf8_bytes() {
    assert_eq!(
        TopicName::from_utf8(b"fleet/vehicles").map(|topic| topic.to_string()),
        Ok("fleet/vehicles".to_owned())
    );
    let Err(TopicError::NotUtf8(source)) = TopicName::from_utf8(&[b'a', 0xff]) else {
        panic!("expected bytes that are not UTF-8 to be refused")
    };
    assert_eq!(source.valid_up_to(), 1);
    assert_eq!(TopicName::from_utf8(b"fleet/#"), Err(TopicError::Wildcard));
}

#[test]
fn a_topic_filter_whose_wildcards_fill_whole_levels_is_accepted() {
    for filter in ["#", "+", "fleet/#", "+/+/speed", "fleet/+/#", "/+", "fleet//#", "fleet/vehicles", "+/"] {
        assert_eq!(filter.parse::<TopicFilter>().map(|topic| topic.to_string()), Ok(filter.to_owned()), "{filter}");
    }
}

#[test]
fn a_topic_filter_whose_wildcard_shares_its_level_or_whose_multi_level_wildcard_is_not_last_is_refused() {
    for filter in ["fleet#", "#/fleet", "fleet/vehicles#", "+fleet", "fleet/+speed/x", "fleet/#/speed", "#/#", "++"] {
        assert_eq!(filter.parse::<TopicFilter>(), Err(TopicError::MisplacedWildcard), "{filter}");
    }
}
