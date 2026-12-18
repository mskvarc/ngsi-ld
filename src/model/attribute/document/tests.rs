//! A lone attribute as a JSON-LD document, with its `@context` (clause 6.3.5): the body of Replace Attribute and of
//! Partial Attribute Update, and the answer of Retrieve Attribute.

use crate::model::{
    Attribute,
    AttributeDocument,
    AttributeFragment,
    AttributeKind,
    AttributeMembers,
    Change,
    Context,
    DateTime,
    DocumentErrorKind,
    EntityId,
    Input,
    InstanceDeletion,
    Lossless,
    MemberError,
    Output,
    Property,
    Relationship,
};
use iri_rs::{IriRefBuf, iri};
use pretty_assertions::assert_eq;

/// The body of Replace Attribute.
type Replacement = AttributeDocument<Attribute<Input>>;

/// The body of Partial Attribute Update.
type Update = AttributeDocument<Change<AttributeFragment, InstanceDeletion>>;

/// The answer of Retrieve Attribute.
type Retrieval = AttributeDocument<Attribute<Output>>;

/// The `@context` member every document below carries.
const CONTEXT_MEMBER: &str = r#""@context":"https://example.org/context.jsonld""#;

/// The context of [`CONTEXT_MEMBER`].
fn context() -> Context {
    Context::from(IriRefBuf::new("https://example.org/context.jsonld").unwrap())
}

/// The object `body` with [`CONTEXT_MEMBER`] added last.
fn with_context(body: &str) -> String {
    match body.strip_suffix('}') {
        Some("{") => format!("{{{CONTEXT_MEMBER}}}"),
        Some(members) => format!("{members},{CONTEXT_MEMBER}}}"),
        None => panic!("{body} is not an object"),
    }
}

/// A body of Partial Attribute Update that carries [`context`].
fn update(attribute: Change<AttributeFragment, InstanceDeletion>) -> Update {
    AttributeDocument {
        attribute,
        context: Some(context()),
    }
}

#[test]
fn a_replace_attribute_body_writes_its_context_last_in_either_form() {
    let observed: DateTime = "2018-08-01T12:03:00Z".parse().unwrap();
    let speed = AttributeDocument {
        attribute: Attribute::from(Property::builder(30).observed_at(observed).build().unwrap()),
        context: Some(context()),
    };
    insta::assert_snapshot!(
        speed.render(Lossless::Normalized),
        @r#"{"type":"Property","value":30,"observedAt":"2018-08-01T12:03:00Z","@context":"https://example.org/context.jsonld"}"#
    );
    insta::assert_snapshot!(
        speed.render(Lossless::Concise),
        @r#"{"value":30,"observedAt":"2018-08-01T12:03:00Z","@context":"https://example.org/context.jsonld"}"#
    );
    let owner: Replacement = AttributeDocument {
        attribute: Attribute::from(Relationship::builder(EntityId::from(iri!("urn:ngsi-ld:Person:Bob"))).build().unwrap()),
        context: Some(context()),
    };
    insta::assert_snapshot!(
        owner.render(Lossless::Normalized),
        @r#"{"type":"Relationship","object":"urn:ngsi-ld:Person:Bob","@context":"https://example.org/context.jsonld"}"#
    );
}

#[test]
fn a_replace_attribute_body_without_a_context_is_the_attribute_alone_and_a_concise_value_is_written_as_an_object() {
    let speed: Replacement = AttributeDocument {
        attribute: Attribute::from(Property::builder(30).build().unwrap()),
        context: None,
    };
    insta::assert_snapshot!(speed.render(Lossless::Normalized), @r#"{"type":"Property","value":30}"#);
    insta::assert_snapshot!(speed.render(Lossless::Concise), @r#"{"value":30}"#);
}

#[test]
fn a_partial_attribute_update_body_writes_its_context_last_whatever_it_changes() {
    let value = Change::Set(AttributeFragment::from(Attribute::from(Property::builder(55).build().unwrap()).into_patch()));
    insta::assert_snapshot!(
        update(value).render(Lossless::Normalized),
        @r#"{"type":"Property","value":55,"@context":"https://example.org/context.jsonld"}"#
    );
    let observed = Change::Set(AttributeFragment::from(
        AttributeMembers::builder()
            .observed_at("2022-03-14T12:51:02Z".parse().unwrap())
            .build()
            .unwrap(),
    ));
    insta::assert_snapshot!(
        update(observed).render(Lossless::Concise),
        @r#"{"observedAt":"2022-03-14T12:51:02Z","@context":"https://example.org/context.jsonld"}"#
    );
    let deletion = Change::Delete(InstanceDeletion::new(AttributeKind::Property));
    insta::assert_snapshot!(
        update(deletion).render(Lossless::Normalized),
        @r#"{"type":"Property","value":"urn:ngsi-ld:null","@context":"https://example.org/context.jsonld"}"#
    );
    let nothing = Change::Set(AttributeFragment::from(AttributeMembers::builder().build().unwrap()));
    insta::assert_snapshot!(update(nothing).render(Lossless::Concise), @r#"{"@context":"https://example.org/context.jsonld"}"#);
}

#[test]
fn a_context_written_before_the_attribute_is_read_and_written_last() {
    let document = Retrieval::parse(
        r#"{"@context":["https://example.org/a.jsonld",{"speed":"https://example.org/speed"}],"type":"Property","value":1}"#,
        Lossless::Normalized,
    )
    .unwrap();
    assert_eq!(
        document.render(Lossless::Normalized).to_string(),
        r#"{"type":"Property","value":1,"@context":["https://example.org/a.jsonld",{"speed":"https://example.org/speed"}]}"#
    );
}

#[test]
fn a_context_that_is_no_context_is_refused_at_its_member() {
    let error = Retrieval::parse(r#"{"type":"Property","value":1,"@context":5}"#, Lossless::Normalized).unwrap_err();
    assert_eq!(error.path.to_string(), "@context", "{error}");
    assert!(matches!(error.kind, DocumentErrorKind::Member(MemberError::Context { .. })), "{error}");
}

#[test]
fn a_context_given_twice_is_refused() {
    let error = Retrieval::parse(
        r#"{"@context":"https://example.org/a.jsonld","type":"Property","value":1,"@context":"https://example.org/b.jsonld"}"#,
        Lossless::Normalized,
    )
    .unwrap_err();
    assert!(
        matches!(error.kind, DocumentErrorKind::Member(MemberError::DuplicateMember { ref member }) if member == "@context"),
        "{error}"
    );
}

#[test]
fn a_retrieve_attribute_answer_round_trips_with_its_output_members_and_its_context_in_either_form() {
    let normalized =
        r#"{"type":"Property","value":80,"observedAt":"2024-05-01T10:00:00Z","createdAt":"2024-05-01T10:00:00Z","modifiedAt":"2024-05-01T10:05:00Z"}"#;
    let concise = r#"{"value":80,"observedAt":"2024-05-01T10:00:00Z","createdAt":"2024-05-01T10:00:00Z","modifiedAt":"2024-05-01T10:05:00Z"}"#;
    for (text, form) in [(normalized, Lossless::Normalized), (concise, Lossless::Concise)] {
        let document = Retrieval::parse(&with_context(text), form).unwrap();
        assert_eq!(document.context, Some(context()));
        assert_eq!(document.render(form).to_string(), with_context(text));
        let bare = Retrieval::parse(text, form).unwrap();
        assert_eq!(bare.context, None);
        assert_eq!(bare.attribute, document.attribute);
        assert_eq!(bare.render(form).to_string(), text);
    }
}

#[test]
fn a_retrieve_attribute_answer_of_several_instances_is_refused() {
    let one = r#"{"type":"Property","value":80}"#;
    assert!(Retrieval::parse(&format!("[{one},{one}]"), Lossless::Normalized).is_err());
}
