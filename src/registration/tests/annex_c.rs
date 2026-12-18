//! The registration of Annex C.3 as ETSI publishes it, and its corrected copy, read as a request and written back.

use crate::{
    model::Input,
    registration::{CSourceRegistration, reader::read_registration},
};
use jstrict::{Print, Value as Json};
use pretty_assertions::assert_eq;

/// Reads a registration a client sends.
fn read(text: &str) -> CSourceRegistration<Input> {
    read_registration(text).unwrap()
}

#[test]
fn the_annex_registration_reads_its_member_of_an_earlier_version_as_a_context_source_property() {
    // `timestamp` is no member of Table 5.2.9-1 in this version, so it is a Context Source Property (clause 4.9).
    let registration = read(include_str!("../../../tests/golden/etsi/ContextSourceRegistration_C.3.json"));
    let properties: Vec<(&str, String)> = registration
        .properties()
        .iter()
        .map(|(name, value)| (name.as_ref(), value.to_string()))
        .collect();
    assert_eq!(properties, [("timestamp", r#"{"startAt":" 2017-11-29T14:53:15Z"}"#.to_owned())]);
}

#[test]
fn the_corrected_copy_of_the_annex_registration_reads_and_writes_back_unchanged() {
    let text = include_str!("../../../tests/golden/etsi-corrected/registration-c3.json");
    let registration = read(text);
    assert_eq!(registration.information().len(), 2);
    assert_eq!(registration.information()[1].entities().len(), 2);
    assert_eq!(registration.information()[0].relationship_names()[0].as_ref(), "isParked");
    assert_eq!(registration.endpoint().as_str(), "http://my.csource.org:1026/");
    assert!(registration.location().is_some());
    assert_eq!(registration.management_interval().map(|interval| interval.end_at()), Some(None));
    assert_eq!(registration.render().to_string(), text.parse::<Json>().unwrap().compact_print().to_string());
}
