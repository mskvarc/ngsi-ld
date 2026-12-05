//! Core strings written as JSON-LD value objects in the members of one attribute a broker writes: the `lang` of a
//! language filter, the `entityIdSealed` of a proof, the `previousValue` of a `GeoProperty` and the items of a concise
//! `objectList` and `previousObjectList`.
//!
//! Each is a string under a Core term with no type mapping, which JSON-LD compaction under a default language or base
//! direction writes as a value object (clause 5.5.7, JSON-LD 1.1 API section 6.3.2). Each reads as the bare string does
//! and is written back bare.

use crate::core_strings::{POINT, reads_as_bare};
use ngsi_ld::model::{Attribute, DocumentError, EntityId, GeoValue, Lossless, Output};

/// Reads one attribute in `form`.
fn attribute(form: Lossless) -> impl Fn(&str) -> Result<Attribute<Output>, DocumentError> {
    move |text| Attribute::<Output>::parse(text, form)
}

/// Writes one attribute in `form`.
fn attribute_text(form: Lossless) -> impl Fn(&Attribute<Output>) -> String {
    move |attribute| attribute.render(form).to_string()
}

/// The `lang` a language filter writes on a Property (clause 4.15) is a Core term with no type mapping.
#[test]
fn the_lang_of_a_property_reads_in_either_spelling() {
    for (form, template) in [
        (Lossless::Normalized, r#"{"type":"Property","value":"Grand Place","lang":%}"#),
        (Lossless::Concise, r#"{"value":"Grand Place","lang":%}"#),
    ] {
        let Attribute::Property(street) = reads_as_bare(template, r#""fr""#, attribute(form), attribute_text(form)) else {
            panic!("expected a Property")
        };
        assert_eq!(street.output().lang.as_ref().map(ToString::to_string).as_deref(), Some("fr"));
    }
}

/// The scoped context of `ngsildproof` in the Core `@context` gives `entityIdSealed` no type mapping (clause 4.5.2.2).
#[test]
fn the_entity_id_sealed_of_a_proof_reads_in_either_spelling() {
    let read = reads_as_bare(
        r#"{"type":"Property","value":1,"ngsildproof":{"type":"Property","entityIdSealed":%,"entityTypeSealed":"Store","value":{"type":"DataIntegrityProof"}}}"#,
        r#""urn:ngsi-ld:Store:002""#,
        attribute(Lossless::Normalized),
        attribute_text(Lossless::Normalized),
    );
    let proof = read.meta().proof.as_deref().unwrap();
    assert_eq!(proof.entity_id_sealed().as_str(), "urn:ngsi-ld:Store:002");
}

/// `previousValue` is represented as `value` is (Table 5.2.7-1), and clause 4.7.2 lets a geometry be a string.
#[test]
fn the_previous_value_of_a_geoproperty_reads_a_geometry_string_in_either_spelling() {
    for (form, template) in [
        (
            Lossless::Normalized,
            r#"{"type":"GeoProperty","value":{"type":"Point","coordinates":[8,40]},"previousValue":%}"#,
        ),
        (Lossless::Concise, r#"{"value":{"type":"Point","coordinates":[8,40]},"previousValue":%}"#),
    ] {
        let Attribute::GeoProperty(location) = reads_as_bare(template, POINT, attribute(form), attribute_text(form)) else {
            panic!("expected a GeoProperty")
        };
        let previous = location.output().previous_value.as_ref().and_then(GeoValue::as_geometry);
        assert!(previous.is_some_and(|geometry| geometry.shape().is_point()), "{template}");
    }
}

/// Clause 4.5.22.3 writes a concise `objectList` as bare ids. `objectList` and `previousObjectList` have a list
/// container and no type mapping, so an id may come as a value object; `object`, which a normalized item holds, maps to
/// `@id`, so a value object there is refused.
#[test]
fn concise_object_list_items_read_as_the_ids_in_either_spelling() {
    let read = reads_as_bare(
        r#"{"objectList":[%,"urn:ngsi-ld:City:Antwerp"],"previousObjectList":[%]}"#,
        r#""urn:ngsi-ld:City:Rotterdam""#,
        attribute(Lossless::Concise),
        attribute_text(Lossless::Concise),
    );
    let Attribute::ListRelationship(cities) = read else {
        panic!("expected a ListRelationship")
    };
    assert_eq!(cities.object_list().first().map(EntityId::as_str), Some("urn:ngsi-ld:City:Rotterdam"));
    assert_eq!(cities.output().previous_object_list.as_ref().map(Vec::len), Some(1));
    let normalized = r#"{"type":"ListRelationship","objectList":[{"object":{"@value":"urn:ngsi-ld:City:Rotterdam"}}]}"#;
    assert!(Attribute::<Output>::parse(normalized, Lossless::Normalized).is_err());
}
