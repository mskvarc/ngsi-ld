//! The `@context` of the body of an answer: where the body can carry it, and how the answer carries it to the request
//! it answers (NGSI-LD clauses 6.3.4 and 6.3.6).

use crate::{
    http::headers::{Accept, ContentType, GeoJsonBody, Link, Prefer},
    model::{Context, NgsiLdMediaType, RawJson, keyword::CONTEXT, representation::write::write_context},
    scripted::{answer::encoded::Unencodable, requested_context::requested_context},
};
use bytes::Bytes;
use headers::{Header, HeaderMapExt};
use http::{HeaderMap, Request, header::LINK};
use jstrict::{Object, Print, Value as Json};

/// A body whose NGSI-LD terms are compacted with an `@context`, by where it can carry that `@context`.
#[derive(Debug)]
pub(crate) enum Compacted {
    /// One document, a JSON object, or a JSON array of documents: each document can carry an `@context` member, and an
    /// empty array has no document to carry it.
    Documents(RawJson),
    /// A `GeoJSON` Feature, which can carry an `@context` member beside its other members or in its `properties`
    /// (Table 5.2.29-1, Annex C.2.3), or a `FeatureCollection`, which can carry one beside its other members (Table
    /// 5.2.30-1) and whose Features carry none (clause 4.5.16.3).
    GeoJson(RawJson),
    /// A body with no place for an `@context` member: a value only attribute fragment (ETSI TS 104 175 clause 5.4.2),
    /// or the metadata of stored `@context`s, whose members clause 5.13.3.5 closes.
    Closed(RawJson),
}

impl Compacted {
    /// The `FeatureCollection` `collection`, refused as [`Unencodable::FeatureContext`] when one of its Features
    /// carries an `@context`, beside its other members or in its `properties` (clause 4.5.16.3).
    pub(super) fn feature_collection(collection: Object) -> Result<Compacted, Unencodable> {
        let carried = collection.get("features").filter_map(Json::as_array).flatten().any(geo_json_carries_context);
        if carried {
            Err(Unencodable::FeatureContext)
        } else {
            Ok(Compacted::GeoJson(RawJson::from_json(Json::Object(collection))))
        }
    }

    /// The JSON of the body.
    pub(super) const fn json(&self) -> &RawJson {
        match self {
            Compacted::Documents(json) | Compacted::GeoJson(json) | Compacted::Closed(json) => json,
        }
    }

    /// Takes the JSON of the body.
    pub(super) fn into_json(self) -> RawJson {
        match self {
            Compacted::Documents(json) | Compacted::GeoJson(json) | Compacted::Closed(json) => json,
        }
    }

    /// The media type of the body, as written before the request it answers is known.
    pub(super) const fn media_type(&self) -> NgsiLdMediaType {
        match self {
            Compacted::Documents(_) | Compacted::Closed(_) => NgsiLdMediaType::Json,
            Compacted::GeoJson(_) => NgsiLdMediaType::GeoJson,
        }
    }

    /// How the answer holding the body carries its `@context`.
    pub(super) fn carriage(self) -> Carriage {
        match self {
            Compacted::Documents(documents) => {
                let documents = documents.into_json();
                if documents.as_array().is_some_and(<[Json]>::is_empty) {
                    Carriage::Linked
                } else if carries_context(&documents) {
                    Carriage::Embedded {
                        documents: RawJson::from_json(documents),
                    }
                } else {
                    Carriage::Negotiated {
                        documents: RawJson::from_json(documents),
                    }
                }
            }
            Compacted::GeoJson(body) => {
                let body = body.into_json();
                if geo_json_carries_context(&body) {
                    Carriage::Unlinked
                } else {
                    Carriage::GeoJson {
                        body: RawJson::from_json(body),
                    }
                }
            }
            Compacted::Closed(_) => Carriage::Linked,
        }
    }
}

/// Where an answer whose body can carry its `@context` either way carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::EnumIter)]
pub(crate) enum Placement {
    /// In a `Link`, beside an `application/json` body of documents or a `GeoJSON` body without an `@context`.
    Link,
    /// In the body: in each document of an `application/ld+json` body, or as the last member of a `GeoJSON` body.
    Body,
}

impl Placement {
    /// The placement the `Accept` of `request` asks for documents: in the body when it weighs `application/ld+json`
    /// above `application/json`, and else in a `Link`, since clause 6.3.4 takes `application/json` among equally
    /// weighted types and for a request without `Accept`. An `Accept` that cannot be read counts as absent.
    fn accepted_by(request: &Request<Bytes>) -> Placement {
        match request.headers().typed_try_get::<Accept>() {
            Ok(Some(accept)) if accept.weight_of(NgsiLdMediaType::JsonLd) > accept.weight_of(NgsiLdMediaType::Json) => Placement::Body,
            Ok(Some(_) | None) | Err(_) => Placement::Link,
        }
    }

    /// The placement the `Prefer` of `request` asks for a `GeoJSON` body: in a `Link` when it states `body=json`, and
    /// else in the body, as `body=ld+json`, the default of clause 6.3.6, asks. A `Prefer` that cannot be read counts
    /// as absent.
    fn preferred_by(request: &Request<Bytes>) -> Placement {
        match request.headers().typed_try_get::<Prefer>() {
            Ok(Some(prefer)) if prefer.geo_json_body() == Some(GeoJsonBody::Json) => Placement::Link,
            Ok(Some(_) | None) | Err(_) => Placement::Body,
        }
    }

    /// The context link naming `context`, when the placement is a `Link` and a `Link` can name `context`.
    fn link(self, context: &Context) -> Option<Link> {
        match self {
            Placement::Link => context_link(context),
            Placement::Body => None,
        }
    }
}

/// How an answer carries the `@context` of its body, the `@context` of the request it answers (clauses 6.3.5 and
/// 6.3.6). A `Link` names that `@context` alone, and only when it is one reference a header field can carry.
#[derive(Debug, Clone)]
pub(crate) enum Carriage {
    /// It carries none: the answer has no body, or a body without NGSI-LD terms, such as a problem or the result of a
    /// 207, whose names are fully qualified, or a `GeoJSON` body carrying an `@context` itself.
    Unlinked,
    /// In a `Link` whatever the request asks, for a body with no place for an `@context`; when no `Link` can name the
    /// `@context`, the answer carries none.
    Linked,
    /// Where the `Prefer` of the request it answers asks, for a `GeoJSON` body without an `@context`: as the last
    /// member of the body, or in a `Link` for `body=json`; as the last member when no `Link` can name the `@context`.
    GeoJson {
        /// The body.
        body: RawJson,
    },
    /// Where the `Accept` of the request it answers asks: in a `Link`, or in each document as
    /// [`Embedded`](Self::Embedded) does; in each document whatever the request asks when no `Link` can name the
    /// `@context`.
    Negotiated {
        /// The documents of the body.
        documents: RawJson,
    },
    /// In each document of an `application/ld+json` body, since one of them carries an `@context` of its own: each
    /// document without one carries the `@context` of the request.
    Embedded {
        /// The documents of the body.
        documents: RawJson,
    },
}

impl Carriage {
    /// The placement `request` asks for the `@context` of a body that can carry it either way: by its `Prefer` for a
    /// `GeoJSON` body, and by its `Accept` for documents.
    pub(crate) fn placement_asked_by(&self, request: &Request<Bytes>) -> Placement {
        match self {
            Carriage::GeoJson { .. } => Placement::preferred_by(request),
            Carriage::Unlinked | Carriage::Linked | Carriage::Negotiated { .. } | Carriage::Embedded { .. } => Placement::accepted_by(request),
        }
    }

    /// Carries the `@context` of the body in the response to `request`, whose headers are `headers`, with the
    /// `@context` of a body that can carry it either way in `placement`; returns the body of the response when it is
    /// not the body of the answer as written.
    pub(crate) fn carry(&self, request: &Request<Bytes>, placement: Placement, headers: &mut HeaderMap) -> Option<Bytes> {
        match self {
            Carriage::Unlinked => None,
            Carriage::Linked => {
                if let Some(link) = context_link(&requested_context(request)) {
                    append_link(headers, &link);
                }
                None
            }
            Carriage::GeoJson { body } => {
                let context = requested_context(request);
                match placement.link(&context) {
                    Some(link) => {
                        append_link(headers, &link);
                        None
                    }
                    None => Some(Bytes::from(with_context(body.to_json(), &context).compact_print().to_string())),
                }
            }
            Carriage::Negotiated { documents } => {
                let context = requested_context(request);
                match placement.link(&context) {
                    Some(link) => {
                        append_link(headers, &link);
                        None
                    }
                    None => Some(json_ld(headers, documents, &context)),
                }
            }
            Carriage::Embedded { documents } => Some(json_ld(headers, documents, &requested_context(request))),
        }
    }
}

/// The JSON-LD context link naming `context`, when a `Link` can: when it is one reference a header field can carry
/// (clause 6.3.5).
fn context_link(context: &Context) -> Option<Link> {
    // The link owns its target, and the context keeps its own.
    context.link_target().and_then(|target| Link::try_json_ld_context(target.clone()).ok())
}

/// Adds the field lines of `link` to `headers`, beside the `Link` lines they hold.
fn append_link(headers: &mut HeaderMap, link: &Link) {
    let mut lines = Vec::new();
    link.encode(&mut lines);
    for line in lines {
        headers.append(LINK, line);
    }
}

/// The `application/ld+json` body of `documents`, each carrying `context` unless it carries an `@context` of its own,
/// with its `Content-Type` set in `headers`.
fn json_ld(headers: &mut HeaderMap, documents: &RawJson, context: &Context) -> Bytes {
    headers.typed_insert(ContentType::NgsiLd(NgsiLdMediaType::JsonLd));
    embedded(documents, context)
}

/// The body of `documents`, each carrying `context` unless it carries an `@context` of its own.
fn embedded(documents: &RawJson, context: &Context) -> Bytes {
    let json = match documents.to_json() {
        Json::Array(items) => Json::Array(items.into_iter().map(|item| with_context(item, context)).collect()),
        document @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Object(_)) => with_context(document, context),
    };
    Bytes::from(json.compact_print().to_string())
}

/// `document` with `context` as its last member, as the writers of documents place it, unless it carries an
/// `@context` of its own.
fn with_context(document: Json, context: &Context) -> Json {
    if has_context(&document) {
        return document;
    }
    match document {
        Json::Object(mut object) => {
            write_context(&mut object, Some(context));
            Json::Object(object)
        }
        other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Array(_)) => other,
    }
}

/// Whether `documents`, a document or an array of them, holds a document carrying an `@context` of its own.
fn carries_context(documents: &Json) -> bool {
    match documents {
        Json::Array(items) => items.iter().any(has_context),
        document @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Object(_)) => has_context(document),
    }
}

/// Whether `body`, a `GeoJSON` Feature or `FeatureCollection`, carries an `@context` beside its other members or, a
/// Feature, in its `properties`.
fn geo_json_carries_context(body: &Json) -> bool {
    has_context(body) || body.as_object().is_some_and(|object| object.get("properties").any(has_context))
}

/// Whether `document` is an object with an `@context` member.
fn has_context(document: &Json) -> bool {
    document.as_object().is_some_and(|object| object.contains_key(CONTEXT))
}

#[cfg(test)]
mod tests {
    use crate::{
        http::headers::{Link, Prefer},
        model::{CORE_CONTEXT, Context, ContextEntry, InlineContext, RawJson},
        scripted::answer::{
            context::{Carriage, Compacted, Placement, carries_context, context_link, embedded, geo_json_carries_context},
            encoded::Unencodable,
        },
    };
    use bytes::Bytes;
    use headers::{Header, HeaderMapExt};
    use http::{HeaderMap, HeaderName, HeaderValue, Method, Request, header::ACCEPT};
    use iri_rs::IriRefBuf;
    use jstrict::Value as Json;
    use pretty_assertions::assert_eq;

    /// A GET with the field lines `lines`, each a header and its value.
    fn request(lines: &[(&HeaderName, &'static str)]) -> Request<Bytes> {
        let mut request = Request::new(Bytes::new());
        for &(name, value) in lines {
            request.headers_mut().append(name, HeaderValue::from_static(value));
        }
        request
    }

    /// A POST whose `application/ld+json` body carries `context`, an inline context no `Link` can name.
    fn posted_with_inline_context(context: &str) -> Request<Bytes> {
        Request::post("http://broker.test/ngsi-ld/v1/entityOperations/query")
            .header("content-type", "application/ld+json")
            .body(Bytes::from(format!(r#"{{"type":"Query","@context":{context}}}"#)))
            .unwrap()
    }

    /// The `@context` the documents are given.
    fn context() -> Context {
        Context::from(IriRefBuf::new("https://example.org/context.jsonld".to_owned()).unwrap())
    }

    /// A Feature without an `@context`.
    const FEATURE: &str = r#"{"id":"a","type":"Feature","geometry":null,"properties":{"type":"T"}}"#;
    /// A Feature carrying an `@context` beside its other members.
    const OWN: &str = r#"{"id":"a","type":"Feature","geometry":null,"properties":{"type":"T"},"@context":"https://example.org/a.jsonld"}"#;
    /// A Feature carrying an `@context` in its `properties`.
    const IN_PROPERTIES: &str = r#"{"id":"a","type":"Feature","geometry":null,"properties":{"type":"T","@context":"https://example.org/a.jsonld"}}"#;

    /// The `FeatureCollection` of `features`.
    fn collection(features: &[&str]) -> Json {
        format!(r#"{{"type":"FeatureCollection","features":[{}]}}"#, features.join(","))
            .parse()
            .unwrap()
    }

    #[test]
    fn a_request_without_an_accept_or_with_an_unreadable_one_asks_for_a_link() {
        assert_eq!(Placement::accepted_by(&request(&[])), Placement::Link);
        assert_eq!(Placement::accepted_by(&request(&[(&ACCEPT, "json")])), Placement::Link);
    }

    #[test]
    fn a_request_asks_for_the_context_in_the_body_only_when_it_weighs_json_ld_above_json() {
        for (accept, placement) in [
            ("application/ld+json", Placement::Body),
            ("application/json;q=0.5, application/ld+json", Placement::Body),
            ("application/ld+json, */*;q=0.1", Placement::Body),
            ("application/ld+json; charset=utf-8", Placement::Body),
            ("application/ld+json, application/json", Placement::Link),
            ("*/*", Placement::Link),
            ("application/*", Placement::Link),
            ("application/ld+json;q=0", Placement::Link),
            ("application/geo+json", Placement::Link),
            (
                "application/ld+json;profile=\"https://example.org/p\";q=0, application/ld+json",
                Placement::Body,
            ),
            ("application/ld+json;profile=\"https://example.org/p\"", Placement::Link),
        ] {
            assert_eq!(Placement::accepted_by(&request(&[(&ACCEPT, accept)])), placement, "{accept}");
        }
    }

    #[test]
    fn a_request_asks_for_the_context_of_a_geo_json_body_in_a_link_only_when_it_prefers_body_json() {
        assert_eq!(Placement::preferred_by(&request(&[])), Placement::Body);
        for (prefer, placement) in [
            ("body=ld+json", Placement::Body),
            ("ngsi-ld=1.9", Placement::Body),
            ("body=xml", Placement::Body),
            ("ngsi-ld=latest, body=json", Placement::Body),
            ("body=json", Placement::Link),
            ("respond-async, ngsi-ld=1.9, BODY=\"json\"", Placement::Link),
        ] {
            assert_eq!(Placement::preferred_by(&request(&[(Prefer::name(), prefer)])), placement, "{prefer}");
        }
    }

    #[test]
    fn a_geo_json_body_is_placed_by_the_prefer_of_the_request_and_documents_by_its_accept() {
        let both = request(&[(&ACCEPT, "application/ld+json"), (Prefer::name(), "body=json")]);
        let geo_json = Compacted::GeoJson(FEATURE.parse().unwrap()).carriage();
        let documents = Compacted::Documents(r#"[{"id":"a"}]"#.parse().unwrap()).carriage();
        assert_eq!(geo_json.placement_asked_by(&both), Placement::Link);
        assert_eq!(documents.placement_asked_by(&both), Placement::Body);
        assert_eq!(geo_json.placement_asked_by(&request(&[])), Placement::Body);
        assert_eq!(documents.placement_asked_by(&request(&[])), Placement::Link);
    }

    #[test]
    fn each_document_without_a_context_takes_it_last_and_one_with_a_context_keeps_its_own() {
        let documents: RawJson = r#"[{"id":"a","type":"T"},{"id":"b","@context":"https://example.org/b.jsonld","type":"T"},{}]"#
            .parse()
            .unwrap();
        let expected = concat!(
            r#"[{"id":"a","type":"T","@context":"https://example.org/context.jsonld"},"#,
            r#"{"id":"b","@context":"https://example.org/b.jsonld","type":"T"},"#,
            r#"{"@context":"https://example.org/context.jsonld"}]"#
        );
        assert_eq!(embedded(&documents, &context()), Bytes::from_static(expected.as_bytes()));
    }

    #[test]
    fn a_single_document_takes_the_context_as_its_last_member() {
        let document: RawJson = r#"{"id":"a","type":"T"}"#.parse().unwrap();
        let expected = r#"{"id":"a","type":"T","@context":"https://example.org/context.jsonld"}"#;
        assert_eq!(embedded(&document, &context()), Bytes::from_static(expected.as_bytes()));
    }

    #[test]
    fn an_empty_array_of_documents_has_no_place_for_a_context() {
        let carriage = Compacted::Documents("[]".parse().unwrap()).carriage();
        assert!(matches!(carriage, Carriage::Linked), "{carriage:?}");
        let mut headers = HeaderMap::new();
        assert_eq!(carriage.carry(&request(&[]), Placement::Body, &mut headers), None);
        assert_eq!(headers.typed_get::<Link>(), Some(Link::try_core_context().unwrap()));
    }

    #[test]
    fn documents_carry_a_context_when_any_of_them_does() {
        for (text, carried) in [
            (r#"{"id":"a"}"#, false),
            (r#"{"id":"a","@context":"https://example.org/a.jsonld"}"#, true),
            (r#"[{"id":"a"},{"id":"b"}]"#, false),
            (r#"[{"id":"a"},{"id":"b","@context":"https://example.org/b.jsonld"}]"#, true),
            ("[]", false),
        ] {
            assert_eq!(carries_context(&text.parse::<Json>().unwrap()), carried, "{text}");
        }
    }

    #[test]
    fn a_geo_json_body_carries_a_context_beside_its_members_or_in_the_properties_of_a_feature() {
        let with_context = r#"{"type":"FeatureCollection","features":[],"@context":"https://example.org/c.jsonld"}"#;
        for (json, carried) in [
            (FEATURE.parse::<Json>().unwrap(), false),
            (OWN.parse().unwrap(), true),
            (IN_PROPERTIES.parse().unwrap(), true),
            (collection(&[FEATURE, FEATURE]), false),
            (with_context.parse().unwrap(), true),
            (collection(&[]), false),
        ] {
            assert_eq!(geo_json_carries_context(&json), carried, "{json:?}");
        }
    }

    #[test]
    fn a_feature_collection_whose_features_carry_a_context_of_their_own_is_refused() {
        for features in [&[FEATURE, OWN][..], &[IN_PROPERTIES, FEATURE][..], &[OWN][..]] {
            let object = collection(features).into_object().unwrap();
            assert_eq!(Compacted::feature_collection(object).unwrap_err(), Unencodable::FeatureContext, "{features:?}");
        }
        for features in [&[FEATURE, FEATURE][..], &[][..]] {
            let object = collection(features).into_object().unwrap();
            let compacted = Compacted::feature_collection(object).unwrap();
            assert!(matches!(compacted, Compacted::GeoJson(_)), "{compacted:?}");
        }
    }

    #[test]
    fn only_a_single_reference_a_header_field_carries_is_named_by_a_link() {
        let reference = IriRefBuf::new("https://example.org/context.jsonld".to_owned()).unwrap();
        assert_eq!(context_link(&context()), Some(Link::try_json_ld_context(reference.clone()).unwrap()));
        let inline: InlineContext = r#"{"speed":"https://example.org/speed"}"#.parse().unwrap();
        let non_ascii = IriRefBuf::new("https://example.org/caf\u{e9}.jsonld".to_owned()).unwrap();
        for unnamed in [
            Context::from(ContextEntry::from(inline)),
            Context::from(vec![ContextEntry::from(reference)]),
            Context::from(non_ascii),
        ] {
            assert_eq!(context_link(&unnamed), None, "{unnamed:?}");
        }
    }

    #[test]
    fn a_body_with_no_place_for_a_context_that_no_link_can_name_carries_none() {
        let request = posted_with_inline_context(r#"{"speed":"https://example.org/speed"}"#);
        let mut headers = HeaderMap::new();
        assert_eq!(Carriage::Linked.carry(&request, Placement::Link, &mut headers), None);
        assert!(headers.is_empty());
    }

    #[test]
    fn a_geo_json_body_takes_the_context_last_in_the_body_and_in_a_link_otherwise() {
        let body: RawJson = r#"{"type":"FeatureCollection","features":[]}"#.parse().unwrap();
        let carriage = Carriage::GeoJson { body };
        let mut headers = HeaderMap::new();
        let carried = carriage.carry(&request(&[]), Placement::Body, &mut headers);
        let expected = format!(r#"{{"type":"FeatureCollection","features":[],"@context":"{CORE_CONTEXT}"}}"#);
        assert_eq!(carried, Some(Bytes::from(expected)));
        assert!(headers.is_empty());
        assert_eq!(carriage.carry(&request(&[]), Placement::Link, &mut headers), None);
        assert_eq!(headers.typed_get::<Link>(), Some(Link::try_core_context().unwrap()));
    }

    #[test]
    fn a_geo_json_body_takes_a_context_that_no_link_can_name_as_its_last_member() {
        let request = posted_with_inline_context(r#"["https://example.org/a.jsonld"]"#);
        let body: RawJson = r#"{"type":"FeatureCollection","features":[]}"#.parse().unwrap();
        let mut headers = HeaderMap::new();
        let carried = Carriage::GeoJson { body }.carry(&request, Placement::Link, &mut headers);
        let expected = r#"{"type":"FeatureCollection","features":[],"@context":["https://example.org/a.jsonld"]}"#;
        assert_eq!(carried, Some(Bytes::from_static(expected.as_bytes())));
        assert!(headers.is_empty());
    }

    #[test]
    fn a_get_names_the_context_of_its_link_and_not_of_its_body() {
        let mut request = posted_with_inline_context(r#"{"speed":"https://example.org/speed"}"#);
        *request.method_mut() = Method::GET;
        let mut headers = HeaderMap::new();
        assert_eq!(Carriage::Linked.carry(&request, Placement::Body, &mut headers), None);
        assert_eq!(headers.typed_get::<Link>(), Some(Link::try_core_context().unwrap()));
    }
}
