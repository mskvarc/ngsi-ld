//! The headers of a request that are compared: `NGSILD-Tenant` (NGSI-LD clause 6.3.14), `NGSILD-Snapshot` (clause
//! 6.3.22), `NGSILD-EntityMap` (clause 6.4.3.2) and the media type of `Content-Type` (clause 6.3.4).

use crate::{
    http::headers::{NgsiLdEntityMap, NgsiLdSnapshot, NgsiLdTenant, OptionalHeader},
    scripted::Strictness,
};
use http::{HeaderMap, HeaderValue, header::CONTENT_TYPE};
use mediatype::MediaTypeBuf;

/// The `Content-Type` of a request: its media type without parameters, or its lines when they are not one media type.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ContentTypeField {
    /// No `Content-Type`.
    Absent,
    /// The media type, without its parameters.
    MediaType(MediaTypeBuf),
    /// Lines that are not one media type.
    Unreadable(Vec<HeaderValue>),
}

impl ContentTypeField {
    /// Reads the `Content-Type` of `headers`.
    fn read(headers: &HeaderMap) -> ContentTypeField {
        let lines: Vec<&HeaderValue> = headers.get_all(CONTENT_TYPE).iter().collect();
        match lines.as_slice() {
            [] => ContentTypeField::Absent,
            [line] => line.to_str().ok().and_then(|text| text.parse::<MediaTypeBuf>().ok()).map_or_else(
                || ContentTypeField::Unreadable(vec![(*line).clone()]),
                |media_type| ContentTypeField::MediaType(MediaTypeBuf::from(media_type.essence())),
            ),
            // The form outlives the request; a header value is shared bytes, so its copy is a reference count.
            several => ContentTypeField::Unreadable(several.iter().map(|&line| line.clone()).collect()),
        }
    }

    /// Whether the field is absent.
    const fn is_absent(&self) -> bool {
        matches!(self, ContentTypeField::Absent)
    }
}

/// The headers of a request that are compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RequestHeaders {
    /// The `NGSILD-Tenant`.
    tenant: OptionalHeader<NgsiLdTenant>,
    /// The `NGSILD-Snapshot`.
    snapshot: OptionalHeader<NgsiLdSnapshot>,
    /// The `NGSILD-EntityMap`.
    entity_map: OptionalHeader<NgsiLdEntityMap>,
    /// The `Content-Type`.
    content_type: ContentTypeField,
}

impl RequestHeaders {
    /// Reads the compared headers of `headers`.
    pub(super) fn read(headers: &HeaderMap) -> RequestHeaders {
        RequestHeaders {
            tenant: OptionalHeader::read(headers),
            snapshot: OptionalHeader::read(headers),
            entity_map: OptionalHeader::read(headers),
            content_type: ContentTypeField::read(headers),
        }
    }

    /// Whether `received` matches these headers, those of an expectation, as closely as `strictness` asks: each
    /// header of the expectation present and equal, and, when exact, the tenant, the snapshot and the entity map
    /// absent where the expectation has none.
    pub(super) fn is_matched_by(&self, received: &RequestHeaders, strictness: Strictness) -> bool {
        is_named_alike(&self.tenant, &received.tenant, strictness)
            && is_named_alike(&self.snapshot, &received.snapshot, strictness)
            && is_named_alike(&self.entity_map, &received.entity_map, strictness)
            && (self.content_type.is_absent() || self.content_type == received.content_type)
    }
}

/// Whether `received` names what `expected`, a header of an expectation, names, as closely as `strictness` asks: the
/// header present and equal when the expectation carries it, and, when exact, absent when it does not.
fn is_named_alike<H: PartialEq>(expected: &OptionalHeader<H>, received: &OptionalHeader<H>, strictness: Strictness) -> bool {
    match strictness {
        Strictness::Partial => expected.is_absent() || expected == received,
        Strictness::Exact => expected == received,
    }
}

#[cfg(test)]
mod tests {
    use crate::scripted::{Strictness, canonical::headers::RequestHeaders};
    use http::{HeaderMap, HeaderValue, header::CONTENT_TYPE};

    fn headers(lines: &[(&'static str, &'static str)]) -> RequestHeaders {
        let mut map = HeaderMap::new();
        for &(name, value) in lines {
            map.append(name, HeaderValue::from_static(value));
        }
        RequestHeaders::read(&map)
    }

    #[test]
    fn a_tenant_of_the_expectation_is_required() {
        let expected = headers(&[("ngsild-tenant", "t1")]);
        assert!(expected.is_matched_by(&headers(&[("ngsild-tenant", "t1")]), Strictness::Partial));
        assert!(!expected.is_matched_by(&headers(&[("ngsild-tenant", "t2")]), Strictness::Partial));
        assert!(!expected.is_matched_by(&headers(&[]), Strictness::Partial));
    }

    #[test]
    fn a_tenant_the_expectation_lacks_is_refused_only_when_exact() {
        let expected = headers(&[]);
        assert!(expected.is_matched_by(&headers(&[("ngsild-tenant", "t1")]), Strictness::Partial));
        assert!(!expected.is_matched_by(&headers(&[("ngsild-tenant", "t1")]), Strictness::Exact));
    }

    #[test]
    fn a_snapshot_or_an_entity_map_of_the_expectation_is_required() {
        for (name, value, other) in [
            ("ngsild-snapshot", "urn:ngsi-ld:Snapshot:1", "urn:ngsi-ld:Snapshot:2"),
            (
                "ngsild-entitymap",
                "/ngsi-ld/v1/entityMaps/urn:ngsi-ld:EntityMap:1",
                "/ngsi-ld/v1/entityMaps/urn:ngsi-ld:EntityMap:2",
            ),
        ] {
            let expected = headers(&[(name, value)]);
            for strictness in [Strictness::Partial, Strictness::Exact] {
                assert!(expected.is_matched_by(&headers(&[(name, value)]), strictness), "{name}");
                assert!(!expected.is_matched_by(&headers(&[(name, other)]), strictness), "{name}");
                assert!(!expected.is_matched_by(&headers(&[]), strictness), "{name}");
            }
        }
    }

    #[test]
    fn a_snapshot_or_an_entity_map_the_expectation_lacks_is_refused_only_when_exact() {
        let expected = headers(&[]);
        for received in [
            headers(&[("ngsild-snapshot", "urn:ngsi-ld:Snapshot:1")]),
            headers(&[("ngsild-entitymap", "/ngsi-ld/v1/entityMaps/urn:ngsi-ld:EntityMap:1")]),
        ] {
            assert!(expected.is_matched_by(&received, Strictness::Partial));
            assert!(!expected.is_matched_by(&received, Strictness::Exact));
        }
    }

    #[test]
    fn a_content_type_the_expectation_lacks_is_ignored_even_when_exact() {
        let expected = headers(&[]);
        for strictness in [Strictness::Partial, Strictness::Exact] {
            assert!(expected.is_matched_by(&headers(&[("content-type", "application/json")]), strictness));
        }
    }

    #[test]
    fn a_content_type_other_than_the_expected_one_is_refused_at_every_strictness() {
        let expected = headers(&[("content-type", "application/json")]);
        for strictness in [Strictness::Partial, Strictness::Exact] {
            assert!(!expected.is_matched_by(&headers(&[("content-type", "application/ld+json")]), strictness));
            assert!(!expected.is_matched_by(&headers(&[]), strictness));
        }
    }

    #[test]
    fn the_media_type_is_compared_without_its_parameters() {
        let expected = headers(&[("content-type", "application/json")]);
        assert!(expected.is_matched_by(&headers(&[("content-type", "application/json; charset=utf-8")]), Strictness::Exact));
        assert!(!expected.is_matched_by(&headers(&[("content-type", "application/ld+json")]), Strictness::Partial));
        assert!(!expected.is_matched_by(&headers(&[(CONTENT_TYPE.as_str(), "not a media type")]), Strictness::Partial));
    }
}
