//! Fragments that delete: the NGSI-LD Null each attribute kind is deleted with (clauses 4.5.0 and 5.4).

use crate::model::{
    Attribute,
    AttributeKind,
    EntityFragment,
    EntityId,
    Lossless,
    ProblemKind,
    Property,
    ScopeChange,
    ValuePatch,
    representation::tests::observed,
};
use iri_rs::iri;
use pretty_assertions::assert_eq;
use strum::IntoEnumIterator;

/// The normalized deletion of a Property is `{"type": "Property", "value": "urn:ngsi-ld:null"}`. A normalized
/// attribute has a mandatory `type` (clause 4.5.2.2), which only a deletion of a known kind can write: `delete_kind`.
/// `delete` knows no kind, so it writes the bare Null of clauses 4.5.3.3 and 5.4 instead.
#[test]
fn deleting_a_property_writes_the_null_value() {
    let fragment = EntityFragment::builder().delete_kind("uncharged", AttributeKind::Property).build().unwrap();
    assert_eq!(
        fragment.render(Lossless::Normalized).to_string(),
        r#"{"uncharged":{"type":"Property","value":"urn:ngsi-ld:null"}}"#
    );
}

#[test]
fn deleting_a_member_in_concise_form_writes_the_bare_null() {
    let fragment = EntityFragment::builder().delete("isParked").build().unwrap();
    assert_eq!(fragment.render(Lossless::Concise).to_string(), r#"{"isParked":"urn:ngsi-ld:null"}"#);
}

#[test]
fn deleting_a_language_property_writes_the_null_language_map() {
    let fragment = EntityFragment::builder()
        .delete_kind("street", AttributeKind::LanguageProperty)
        .build()
        .unwrap();
    assert_eq!(
        fragment.render(Lossless::Normalized).to_string(),
        r#"{"street":{"type":"LanguageProperty","languageMap":{"@none":"urn:ngsi-ld:null"}}}"#
    );
}

#[test]
fn deleting_a_list_property_writes_a_one_null_list() {
    let fragment = EntityFragment::builder()
        .delete_kind("tyreTreadDepths", AttributeKind::ListProperty)
        .build()
        .unwrap();
    assert_eq!(
        fragment.render(Lossless::Normalized).to_string(),
        r#"{"tyreTreadDepths":{"type":"ListProperty","valueList":["urn:ngsi-ld:null"]}}"#
    );
}

#[test]
fn the_fragment_of_clause_5_4_example_2() {
    let fragment = EntityFragment::builder()
        .id(EntityId::from(iri!("urn:ngsi-ld:TemperatureSensor:001")))
        .entity_type("TemperatureSensor")
        .property("batteryLevel", Property::builder(7).observed_at(observed()))
        .delete_sub_attribute("batteryLevel", "providedBy")
        .delete_kind("uncharged", AttributeKind::Property)
        .build()
        .unwrap();
    assert_eq!(
        fragment.render(Lossless::Normalized).to_string(),
        r#"{"id":"urn:ngsi-ld:TemperatureSensor:001","type":"TemperatureSensor","batteryLevel":{"type":"Property","value":7,"observedAt":"2022-03-14T12:51:02.000Z","providedBy":"urn:ngsi-ld:null"},"uncharged":{"type":"Property","value":"urn:ngsi-ld:null"}}"#
    );
}

#[test]
fn deleting_one_instance_writes_its_dataset_id() {
    let fragment = EntityFragment::builder()
        .delete_instance("speed", AttributeKind::Property, iri!("urn:ngsi-ld:dataset:gps"))
        .build()
        .unwrap();
    assert_eq!(
        fragment.render(Lossless::Normalized).to_string(),
        r#"{"speed":{"type":"Property","value":"urn:ngsi-ld:null","datasetId":"urn:ngsi-ld:dataset:gps"}}"#
    );
}

#[test]
fn deleting_a_sub_attribute_of_an_attribute_the_fragment_does_not_set_is_reported() {
    let error = EntityFragment::builder()
        .delete_sub_attribute("batteryLevel", "providedBy")
        .build()
        .unwrap_err();
    assert!(matches!(&error.problems()[0].kind, ProblemKind::SubAttributeOfUnsetAttribute { .. }));
}

#[test]
fn a_kindless_deletion_is_the_bare_null_in_normalized_form_too() {
    let fragment = EntityFragment::builder().delete("uncharged").build().unwrap();
    assert_eq!(fragment.render(Lossless::Normalized).to_string(), r#"{"uncharged":"urn:ngsi-ld:null"}"#);
}

#[test]
fn every_change_a_fragment_builder_makes_is_written_in_both_forms() {
    let mut builder = EntityFragment::builder()
        .scope(ScopeChange::Delete)
        .property("speed", Property::builder(0).property("source", "radar"))
        .delete_sub_attribute("speed", "accuracy")
        .delete("isParked")
        .delete_instance("brand", AttributeKind::Property, iri!("urn:ngsi-ld:Dataset:a"))
        .property("brand", Property::builder("Mercedes").dataset_id(iri!("urn:ngsi-ld:Dataset:b")));
    for kind in AttributeKind::iter() {
        builder = builder.delete_kind(format!("gone{kind}").as_str(), kind);
    }
    let fragment = builder.build().unwrap();
    insta::assert_snapshot!(
        fragment.render(Lossless::Normalized),
        @r#"{"scope":"urn:ngsi-ld:null","speed":{"type":"Property","value":0,"source":{"type":"Property","value":"radar"},"accuracy":"urn:ngsi-ld:null"},"isParked":"urn:ngsi-ld:null","brand":[{"type":"Property","value":"urn:ngsi-ld:null","datasetId":"urn:ngsi-ld:Dataset:a"},{"type":"Property","value":"Mercedes","datasetId":"urn:ngsi-ld:Dataset:b"}],"goneProperty":{"type":"Property","value":"urn:ngsi-ld:null"},"goneGeoProperty":{"type":"GeoProperty","value":"urn:ngsi-ld:null"},"goneLanguageProperty":{"type":"LanguageProperty","languageMap":{"@none":"urn:ngsi-ld:null"}},"goneVocabProperty":{"type":"VocabProperty","vocab":"urn:ngsi-ld:null"},"goneListProperty":{"type":"ListProperty","valueList":["urn:ngsi-ld:null"]},"goneJsonProperty":{"type":"JsonProperty","json":"urn:ngsi-ld:null"},"goneRelationship":{"type":"Relationship","object":"urn:ngsi-ld:null"},"goneListRelationship":{"type":"ListRelationship","objectList":["urn:ngsi-ld:null"]}}"#
    );
    insta::assert_snapshot!(
        fragment.render(Lossless::Concise),
        @r#"{"scope":"urn:ngsi-ld:null","speed":{"value":0,"source":"radar","accuracy":"urn:ngsi-ld:null"},"isParked":"urn:ngsi-ld:null","brand":[{"value":"urn:ngsi-ld:null","datasetId":"urn:ngsi-ld:Dataset:a"},{"value":"Mercedes","datasetId":"urn:ngsi-ld:Dataset:b"}],"goneProperty":{"value":"urn:ngsi-ld:null"},"goneGeoProperty":{"type":"GeoProperty","value":"urn:ngsi-ld:null"},"goneLanguageProperty":{"languageMap":{"@none":"urn:ngsi-ld:null"}},"goneVocabProperty":{"vocab":"urn:ngsi-ld:null"},"goneListProperty":{"valueList":["urn:ngsi-ld:null"]},"goneJsonProperty":{"json":"urn:ngsi-ld:null"},"goneRelationship":{"object":"urn:ngsi-ld:null"},"goneListRelationship":{"objectList":["urn:ngsi-ld:null"]}}"#
    );
}

/// A merge removes a member of a Property value with the NGSI-LD Null nested where the member stands (clause 5.5.12).
#[test]
fn a_merge_fragment_writes_the_null_nested_in_a_value_and_its_attributes_in_the_order_given() {
    let address = Property::merge_builder(ValuePatch::new().delete("street").set("city", "Berlin"))
        .build()
        .unwrap();
    let fragment = EntityFragment::builder()
        .patch("address", Attribute::from(address))
        .property("speed", 5)
        .delete("isParked")
        .build()
        .unwrap();
    insta::assert_snapshot!(
        fragment.render(Lossless::Normalized),
        @r#"{"address":{"type":"Property","value":{"street":"urn:ngsi-ld:null","city":"Berlin"}},"speed":{"type":"Property","value":5},"isParked":"urn:ngsi-ld:null"}"#
    );
}
