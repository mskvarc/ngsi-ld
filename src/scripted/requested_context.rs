//! The `@context` a request names (NGSI-LD clause 6.3.5), in which it is matched and which its answer carries.

use crate::{
    http::headers::{ContentType, LinkValue, link::header::read_line},
    model::{Context, NgsiLdMediaType, context::core_context_reference, keyword::CONTEXT},
};
use bytes::Bytes;
use headers::HeaderMapExt;
use http::{Method, Request, header::LINK};
use jstrict::Value as Json;

/// The `@context` of `request` (clause 6.3.5): the `@context` member of its body when it is a POST, PATCH or PUT whose
/// body is an `application/ld+json` object, else the target of the first JSON-LD context link of its `Link` lines,
/// else the core context.
///
/// A body, a member or a link-value that cannot be read counts as absent, so a malformed context link names no
/// `@context` and the core context stands in for it.
pub(super) fn requested_context(request: &Request<Bytes>) -> Context {
    body_context(request)
        .or_else(|| linked_context(request))
        .unwrap_or_else(|| Context::from(core_context_reference()))
}

/// The `@context` member of the body of `request`, when it is a POST, PATCH or PUT whose body is an
/// `application/ld+json` object.
fn body_context(request: &Request<Bytes>) -> Option<Context> {
    let carried_in_body = [Method::POST, Method::PATCH, Method::PUT].contains(request.method())
        && request.headers().typed_get::<ContentType>() == Some(ContentType::NgsiLd(NgsiLdMediaType::JsonLd));
    if !carried_in_body {
        return None;
    }
    let mut body = str::from_utf8(request.body()).ok()?.parse::<Json>().ok()?.into_object()?;
    let member = body.remove_unique(CONTEXT).ok().flatten()?;
    Context::from_json(member.value).ok()
}

/// The target of the first JSON-LD context link of the `Link` lines of `request`, each link-value that does not parse
/// skipped.
fn linked_context(request: &Request<Bytes>) -> Option<Context> {
    request
        .headers()
        .get_all(LINK)
        .iter()
        .flat_map(|line| read_line(line).values)
        .find(LinkValue::is_context_link)
        // The context owns its reference, and a link-value only lends its target.
        .map(|value| Context::from(value.target().clone()))
}

#[cfg(test)]
mod tests {
    use crate::{
        model::{CORE_CONTEXT, Context, ContextEntry, InlineContext},
        scripted::requested_context::requested_context,
    };
    use bytes::Bytes;
    use http::{Method, Request};
    use iri_rs::IriRefBuf;
    use pretty_assertions::assert_eq;

    /// The context link naming `url`.
    fn context_link(url: &str) -> String {
        format!(r#"<{url}>; rel="http://www.w3.org/ns/json-ld#context"; type="application/ld+json""#)
    }

    /// A request of `method` with `content_type`, the `Link` lines `links` and `body`.
    fn request(method: Method, content_type: Option<&str>, links: &[&str], body: &str) -> Request<Bytes> {
        let mut builder = Request::builder().method(method).uri("http://broker.test/ngsi-ld/v1/entities");
        if let Some(content_type) = content_type {
            builder = builder.header("content-type", content_type);
        }
        for link in links {
            builder = builder.header("link", *link);
        }
        builder.body(Bytes::from(body.to_owned())).unwrap()
    }

    /// The `@context` that is the reference `url`.
    fn reference(url: &str) -> Context {
        Context::from(IriRefBuf::new(url.to_owned()).unwrap())
    }

    #[test]
    fn a_post_patch_or_put_in_json_ld_names_the_context_of_its_body() {
        let body = r#"{"type":"Query","@context":"https://example.org/body.jsonld"}"#;
        for method in [Method::POST, Method::PATCH, Method::PUT] {
            let sent = request(method, Some("application/ld+json"), &[], body);
            assert_eq!(requested_context(&sent), reference("https://example.org/body.jsonld"));
        }
    }

    #[test]
    fn an_inline_or_array_context_of_the_body_is_read_as_it_is() {
        let inline: InlineContext = r#"{"speed":"https://example.org/speed"}"#.parse().unwrap();
        let sent = request(
            Method::POST,
            Some("application/ld+json"),
            &[],
            r#"{"type":"Query","@context":["https://example.org/a.jsonld",{"speed":"https://example.org/speed"}]}"#,
        );
        let expected = Context::from(vec![
            ContextEntry::from(IriRefBuf::new("https://example.org/a.jsonld".to_owned()).unwrap()),
            ContextEntry::from(inline),
        ]);
        assert_eq!(requested_context(&sent), expected);
    }

    #[test]
    fn a_body_that_is_not_json_ld_or_not_sent_by_a_post_patch_or_put_names_nothing() {
        let body = r#"{"type":"Query","@context":"https://example.org/body.jsonld"}"#;
        let link = context_link("https://example.org/link.jsonld");
        for sent in [
            request(Method::POST, Some("application/json"), &[&link], body),
            request(Method::GET, Some("application/ld+json"), &[&link], body),
            request(Method::DELETE, Some("application/ld+json"), &[&link], body),
        ] {
            assert_eq!(requested_context(&sent), reference("https://example.org/link.jsonld"));
        }
    }

    #[test]
    fn a_json_ld_body_without_a_readable_context_member_falls_back_on_the_link_and_then_the_core_context() {
        let link = context_link("https://example.org/link.jsonld");
        for body in [
            r#"{"type":"Query"}"#,
            r#"[{"id":"urn:ngsi-ld:Vehicle:A4567","@context":"https://example.org/body.jsonld"}]"#,
            r#"{"type":"Query","@context":7}"#,
            "not json",
        ] {
            let linked = request(Method::POST, Some("application/ld+json"), &[&link], body);
            assert_eq!(requested_context(&linked), reference("https://example.org/link.jsonld"), "{body}");
            let unlinked = request(Method::POST, Some("application/ld+json"), &[], body);
            assert_eq!(requested_context(&unlinked), reference(CORE_CONTEXT.as_str()), "{body}");
        }
    }

    #[test]
    fn the_first_context_link_is_read_among_other_link_values() {
        let profile = r#"<https://uri.etsi.org/ngsi-ld/profile/version>; rel="profile""#;
        let first = context_link("https://example.org/first.jsonld");
        let second = context_link("https://example.org/second.jsonld");
        let sent = request(Method::GET, None, &[profile, &format!("{first}, {second}")], "");
        assert_eq!(requested_context(&sent), reference("https://example.org/first.jsonld"));
    }

    #[test]
    fn a_request_without_a_context_link_names_the_core_context() {
        let profile = r#"<https://uri.etsi.org/ngsi-ld/profile/version>; rel="profile""#;
        for links in [&[][..], &[profile][..]] {
            assert_eq!(requested_context(&request(Method::GET, None, links, "")), reference(CORE_CONTEXT.as_str()));
        }
    }

    #[test]
    fn a_malformed_context_link_counts_as_absent() {
        let malformed = r#"https://example.org/context.jsonld; rel="http://www.w3.org/ns/json-ld#context""#;
        assert_eq!(
            requested_context(&request(Method::GET, None, &[malformed], "")),
            reference(CORE_CONTEXT.as_str())
        );
        let beside = format!("{malformed}, {}", context_link("https://example.org/next.jsonld"));
        assert_eq!(
            requested_context(&request(Method::GET, None, &[&beside], "")),
            reference("https://example.org/next.jsonld")
        );
    }
}
