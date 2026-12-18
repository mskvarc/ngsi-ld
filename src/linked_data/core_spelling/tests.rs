use crate::{
    linked_data::{
        ActiveContext,
        fixtures::{active, core},
    },
    model::{DocumentErrorKind, MemberError},
};
use jstrict::Print;
use pretty_assertions::assert_eq;

/// `document`, compacted against `context`, in the Core spelling.
fn spelled(context: &ActiveContext, document: &str) -> String {
    context.core_spelling(document).unwrap()
}

/// `json` printed compactly, as the Core spelling prints a document.
fn compact(json: &str) -> String {
    json.parse::<jstrict::Value>().unwrap().compact_print().to_string()
}

/// An entity whose one attribute, `a`, is `attribute`, as compact text.
fn entity(attribute: &str) -> String {
    format!(r#"{{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle","a":{attribute}}}"#)
}

#[tokio::test]
async fn a_document_in_the_core_spelling_is_written_back_as_it_is() {
    let document = compact(
        r#"{
            "id": "urn:ngsi-ld:Vehicle:A4567",
            "type": "Vehicle",
            "speed": {"type": "Property", "value": 80, "observedAt": "2024-05-01T10:00:00Z", "unitCode": "KMH", "datasetId": "urn:ngsi-ld:Dataset:1"},
            "brand": {"type": "Property", "value": ["a", ["b", null], {"street": "x", "n": 3}]},
            "label": {"type": "Property", "value": {"@value": "Ninja", "@language": "en"}},
            "when": {"type": "Property", "value": {"type": "DateTime", "@value": "2024-05-01T10:00:00Z"}},
            "raw": {"type": "JsonProperty", "json": {"a": null, "@value": 1}},
            "owner": {"type": "Relationship", "object": "urn:ngsi-ld:Person:1"},
            "list": {"type": "ListProperty", "valueList": [1, 2]},
            "location": {"type": "GeoProperty", "value": {"type": "Point", "coordinates": [8, 40]}},
            "name": {"type": "LanguageProperty", "languageMap": {"fr": "Voiture", "@none": "Car"}},
            "kind": {"type": "VocabProperty", "vocab": "Vehicle"},
            "scope": ["/Madrid", "/Spain"],
            "@context": "https://uri.etsi.org/ngsi-ld/v1/ngsi-ld-core-context-v1.9.jsonld"
        }"#,
    );
    for context in [core().await, active(r#"{"Vehicle": "https://example.org/Vehicle"}"#).await] {
        assert_eq!(spelled(&context, &document), document);
    }
}

/// The issue's example: aliases of `@value` read under a user `@context` with a default language.
#[tokio::test]
async fn an_alias_of_value_is_read_as_the_keyword() {
    let context = active(r#"{"v": "@value", "@language": "fr"}"#).await;
    assert_eq!(
        spelled(&context, &entity(r#"{"type":"Property","value":1,"unitCode":{"v":"CEL"}}"#)),
        entity(r#"{"type":"Property","value":1,"unitCode":"CEL"}"#)
    );
    assert_eq!(
        spelled(
            &context,
            &entity(r#"{"type":"Property","value":{"type":"DateTime","v":"2024-05-01T10:00:00Z"}}"#)
        ),
        entity(r#"{"type":"Property","value":{"type":"DateTime","@value":"2024-05-01T10:00:00Z"}}"#)
    );
    assert_eq!(
        spelled(&context, &entity(r#"{"type":"Property","value":{"v":"x","@language":"de"}}"#)),
        entity(r#"{"type":"Property","value":{"@value":"x","@language":"de"}}"#)
    );
}

#[tokio::test]
async fn aliases_of_language_direction_and_json_are_read_as_the_keywords() {
    let context = active(r#"{"tag": "@language", "dir": "@direction", "J": "@json"}"#).await;
    assert_eq!(
        spelled(&context, &entity(r#"{"type":"Property","value":{"@value":"x","tag":"fr","dir":"rtl"}}"#)),
        entity(r#"{"type":"Property","value":{"@value":"x","@language":"fr","@direction":"rtl"}}"#)
    );
    // The core context defines `lang`, and its definition takes precedence over the user's (clause 5.5.7).
    let core_term = active(r#"{"lang": "@language"}"#).await;
    assert_eq!(
        spelled(&core_term, &entity(r#"{"type":"Property","value":1,"lang":"fr"}"#)),
        entity(r#"{"type":"Property","value":1,"lang":"fr"}"#)
    );
    assert_eq!(
        spelled(&context, &entity(r#"{"type":"Property","value":{"type":"J","@value":{"a":null}}}"#)),
        entity(r#"{"type":"Property","value":{"type":"@json","@value":{"a":null}}}"#)
    );
}

/// JSON-LD 1.1 section 4.2.4: the default language applies to every string that is not type coerced.
#[tokio::test]
async fn a_bare_string_takes_the_default_language_and_a_value_object_keeps_none() {
    let context = active(r#"{"@language": "fr"}"#).await;
    assert_eq!(
        spelled(
            &context,
            &entity(r#"{"type":"Property","value":"x","unitCode":"CEL","observedAt":"2024-05-01T10:00:00Z","previousValue":{"@value":"y"}}"#)
        ),
        entity(
            r#"{"type":"Property","value":{"@value":"x","@language":"fr"},"unitCode":{"@value":"CEL","@language":"fr"},"observedAt":"2024-05-01T10:00:00Z","previousValue":"y"}"#
        )
    );
    assert_eq!(
        spelled(&context, &entity(r#"{"type":"Property","value":[1,true,"a",{"street":"b"}]}"#)),
        entity(r#"{"type":"Property","value":[1,true,{"@value":"a","@language":"fr"},{"street":{"@value":"b","@language":"fr"}}]}"#)
    );
}

#[tokio::test]
async fn a_bare_string_takes_the_default_direction() {
    let context = active(r#"{"@direction": "rtl"}"#).await;
    assert_eq!(
        spelled(&context, &entity(r#"{"type":"Property","value":"x"}"#)),
        entity(r#"{"type":"Property","value":{"@value":"x","@direction":"rtl"}}"#)
    );
}

#[tokio::test]
async fn a_member_under_a_user_term_mapped_to_json_holds_a_json_literal() {
    let context = active(r#"{"cfg": {"@id": "https://example.org/cfg", "@type": "@json"}}"#).await;
    assert_eq!(
        spelled(&context, &entity(r#"{"type":"Property","value":{"cfg":{"@value":"w"}}}"#)),
        entity(r#"{"type":"Property","value":{"cfg":{"type":"@json","@value":{"@value":"w"}}}}"#)
    );
}

#[tokio::test]
async fn aliases_of_id_and_type_name_the_members_id_and_type() {
    let context = active(r#"{"i": "@id", "t": "@type"}"#).await;
    assert_eq!(
        spelled(&context, r#"{"i":"urn:ngsi-ld:Vehicle:A4567","t":"Vehicle","a":{"t":"Property","value":1}}"#),
        entity(r#"{"type":"Property","value":1}"#)
    );
}

#[tokio::test]
async fn a_term_for_the_iri_of_a_core_term_names_the_core_member() {
    let context = active(
        r#"{"v": "https://uri.etsi.org/ngsi-ld/hasValue", "P": "https://uri.etsi.org/ngsi-ld/Property", "seen": {"@id": "https://uri.etsi.org/ngsi-ld/observedAt", "@type": "https://uri.etsi.org/ngsi-ld/DateTime"}}"#,
    )
    .await;
    assert_eq!(
        spelled(&context, &entity(r#"{"type":"P","v":1,"seen":"2024-05-01T10:00:00Z"}"#)),
        entity(r#"{"type":"Property","value":1,"observedAt":"2024-05-01T10:00:00Z"}"#)
    );
}

#[tokio::test]
async fn a_compact_iri_or_an_iri_of_a_core_term_names_the_core_member() {
    let context = core().await;
    assert_eq!(
        spelled(
            &context,
            &entity(r#"{"type":"ngsi-ld:Property","ngsi-ld:hasValue":1,"https://uri.etsi.org/ngsi-ld/unitCode":"CEL"}"#)
        ),
        entity(r#"{"type":"Property","value":1,"unitCode":"CEL"}"#)
    );
}

#[tokio::test]
async fn a_vocabulary_value_that_expands_to_a_core_term_is_written_as_it() {
    let context = active(r#"{"P": "https://uri.etsi.org/ngsi-ld/Property", "Car": "https://example.org/Car"}"#).await;
    assert_eq!(
        spelled(&context, &entity(r#"{"type":"VocabProperty","vocab":["P","Car"]}"#)),
        entity(r#"{"type":"VocabProperty","vocab":["Property","Car"]}"#)
    );
}

#[tokio::test]
async fn a_user_term_with_a_type_mapping_writes_its_values_as_typed_values_or_references() {
    let context = active(
        r#"{"when": {"@id": "https://example.org/when", "@type": "https://uri.etsi.org/ngsi-ld/DateTime"}, "ref": {"@id": "https://example.org/ref", "@type": "@id"}, "code": {"@id": "https://example.org/code", "@type": "https://example.org/Code"}}"#,
    )
    .await;
    assert_eq!(
        spelled(
            &context,
            &entity(r#"{"type":"Property","value":{"when":"2024-05-01T10:00:00Z","ref":"urn:x","code":7}}"#)
        ),
        entity(
            r#"{"type":"Property","value":{"when":{"type":"DateTime","@value":"2024-05-01T10:00:00Z"},"ref":{"id":"urn:x"},"code":{"type":"https://example.org/Code","@value":7}}}"#
        )
    );
}

#[tokio::test]
async fn a_node_reference_under_a_core_term_mapped_to_id_is_written_bare() {
    let coerced = active(r#"{"obj": {"@id": "https://uri.etsi.org/ngsi-ld/hasObject", "@type": "@id"}}"#).await;
    let plain = active(r#"{"obj": "https://uri.etsi.org/ngsi-ld/hasObject"}"#).await;
    for (context, written) in [
        (&coerced, r#"{"type":"Relationship","obj":"urn:ngsi-ld:Person:1"}"#),
        (&plain, r#"{"type":"Relationship","obj":{"@id":"urn:ngsi-ld:Person:1"}}"#),
    ] {
        assert_eq!(
            spelled(context, &entity(written)),
            entity(r#"{"type":"Relationship","object":"urn:ngsi-ld:Person:1"}"#)
        );
    }
    // A string under a term with no type mapping is a string, no reference, and keeps the default language.
    let tagged = active(r#"{"obj": "https://uri.etsi.org/ngsi-ld/hasObject", "@language": "fr"}"#).await;
    assert_eq!(
        spelled(&tagged, &entity(r#"{"type":"Relationship","obj":"urn:ngsi-ld:Person:1"}"#)),
        entity(r#"{"type":"Relationship","object":{"@value":"urn:ngsi-ld:Person:1","@language":"fr"}}"#)
    );
}

#[tokio::test]
async fn a_nesting_member_holds_members_of_the_object_that_holds_it() {
    let context = active(r#"{"meta": "@nest"}"#).await;
    assert_eq!(
        spelled(
            &context,
            &entity(r#"{"type":"Property","value":1,"meta":{"observedAt":"2024-05-01T10:00:00Z","unitCode":"CEL"}}"#)
        ),
        entity(r#"{"type":"Property","value":1,"observedAt":"2024-05-01T10:00:00Z","unitCode":"CEL"}"#)
    );
    let error = context.core_spelling(&entity(r#"{"type":"Property","value":1,"meta":5}"#)).unwrap_err();
    assert!(matches!(error.kind, DocumentErrorKind::Member(MemberError::NotAnObject)));
    assert_eq!(error.path.to_string(), "a.meta");
}

#[tokio::test]
async fn a_language_map_and_language_tagged_strings_are_regrouped_between_containers() {
    let context = active(
        r#"{"labels": "https://uri.etsi.org/ngsi-ld/hasLanguageMap", "label": {"@id": "https://uri.etsi.org/ngsi-ld/hasValue", "@container": "@language"}}"#,
    )
    .await;
    assert_eq!(
        spelled(
            &context,
            &entity(r#"{"type":"LanguageProperty","labels":[{"@value":"Voiture","@language":"fr"},"Car"]}"#)
        ),
        entity(r#"{"type":"LanguageProperty","languageMap":{"fr":"Voiture","@none":"Car"}}"#)
    );
    assert_eq!(
        spelled(&context, &entity(r#"{"type":"Property","label":{"fr":"Voiture","en":"Car"}}"#)),
        entity(r#"{"type":"Property","value":[{"@value":"Voiture","@language":"fr"},{"@value":"Car","@language":"en"}]}"#)
    );
    let error = context.core_spelling(&entity(r#"{"type":"LanguageProperty","labels":5}"#)).unwrap_err();
    assert!(matches!(error.kind, DocumentErrorKind::Member(MemberError::ContainerMismatch)));
    assert_eq!(error.path.to_string(), "a.labels");
}

#[tokio::test]
async fn a_list_is_regrouped_between_containers_and_values_that_form_none_are_refused() {
    let context =
        active(r#"{"vals": "https://uri.etsi.org/ngsi-ld/hasValueList", "seq": {"@id": "https://uri.etsi.org/ngsi-ld/hasValue", "@container": "@list"}}"#)
            .await;
    assert_eq!(
        spelled(&context, &entity(r#"{"type":"ListProperty","vals":{"@list":[1,2]}}"#)),
        entity(r#"{"type":"ListProperty","valueList":[1,2]}"#)
    );
    assert_eq!(
        spelled(&context, &entity(r#"{"type":"Property","seq":[1,2]}"#)),
        entity(r#"{"type":"Property","value":{"@list":[1,2]}}"#)
    );
    let error = context.core_spelling(&entity(r#"{"type":"ListProperty","vals":[1,2]}"#)).unwrap_err();
    assert!(matches!(error.kind, DocumentErrorKind::Member(MemberError::ContainerMismatch)));
}

#[tokio::test]
async fn a_reverse_property_is_written_under_reverse() {
    let context = active(r#"{"ownerOf": {"@reverse": "https://example.org/owner"}}"#).await;
    assert_eq!(
        spelled(&context, &entity(r#"{"type":"Relationship","object":"urn:x","ownerOf":{"id":"urn:y"}}"#)),
        entity(r#"{"type":"Relationship","object":"urn:x","@reverse":{"ownerOf":{"id":"urn:y"}}}"#)
    );
}

#[tokio::test]
async fn the_structure_of_values_is_kept() {
    let context = active(r#"{"v": "@value"}"#).await;
    for attribute in [
        r#"{"type":"Property","value":[[1,2],[3]]}"#,
        r#"{"type":"Property","value":null}"#,
        r#"{"type":"Property","value":[{"a":[[{"b":1}]]}]}"#,
    ] {
        assert_eq!(spelled(&context, &entity(attribute)), entity(attribute));
    }
}

#[tokio::test]
async fn an_at_context_member_is_kept_as_written() {
    let context = active(r#"{"v": "@value"}"#).await;
    let document =
        r#"{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle","@context":[{"v":"@value"},"https://uri.etsi.org/ngsi-ld/v1/ngsi-ld-core-context-v1.9.jsonld"]}"#;
    assert_eq!(spelled(&context, document), document);
}

#[tokio::test]
async fn every_entity_of_an_array_is_written_in_the_core_spelling() {
    let context = active(r#"{"i": "@id"}"#).await;
    assert_eq!(
        spelled(&context, r#"[{"i":"urn:a","type":"T"},{"i":"urn:b","type":"T"}]"#),
        r#"[{"id":"urn:a","type":"T"},{"id":"urn:b","type":"T"}]"#
    );
}

#[tokio::test]
async fn the_members_of_a_proof_are_read_under_the_scoped_contexts_of_the_core_context() {
    let context = active(r#"{"@language": "fr"}"#).await;
    let proof = r#"{"type":"Property","value":{"type":"DataIntegrityProof","cryptosuite":"eddsa-rdfc-2022","proofValue":"z58D","nonce":"abc"},"entityIdSealed":"urn:ngsi-ld:Vehicle:A4567","entityTypeSealed":"Vehicle"}"#;
    assert_eq!(
        spelled(&context, &entity(&format!(r#"{{"type":"Property","value":1,"ngsildproof":{proof}}}"#))),
        entity(
            r#"{"type":"Property","value":1,"ngsildproof":{"type":"Property","value":{"type":"DataIntegrityProof","cryptosuite":"eddsa-rdfc-2022","proofValue":"z58D","nonce":{"@value":"abc","@language":"fr"}},"entityIdSealed":{"@value":"urn:ngsi-ld:Vehicle:A4567","@language":"fr"},"entityTypeSealed":"Vehicle"}}"#
        )
    );
}

#[tokio::test]
async fn text_that_is_no_json_is_refused() {
    let error = core().await.core_spelling("{").unwrap_err();
    assert!(matches!(error.kind, DocumentErrorKind::Member(MemberError::NotJson)));
}
