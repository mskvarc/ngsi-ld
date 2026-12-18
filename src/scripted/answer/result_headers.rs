//! The headers a page and a retrieval carry beside their body (NGSI-LD clauses 4.3.6.8, 6.3.10, 6.3.13, 6.3.17 and
//! 6.4.3.2), written as the response holds them.

use crate::{
    http::{
        Coverage,
        headers::{Link, LinkValue, PreferenceApplied, RelationType},
        result_headers::ResultHeaders,
    },
    scripted::answer::encoded::{EncodedAnswer, Unencodable},
};
use headers::Header;
use http::header::LINK;
use iri_rs::IriRefBuf;
use url::Url;

/// The answer with a `Link` to each target of `links` that is present, under its relation type (clause 6.3.10, ETSI
/// TS 104 176 clause 6.4.7.3). The targets are absolute, so they read back as they are whatever the request.
pub(super) fn with_links<'u>(answer: EncodedAnswer, links: impl IntoIterator<Item = (RelationType, Option<&'u Url>)>) -> Result<EncodedAnswer, Unencodable> {
    let values = links
        .into_iter()
        .filter_map(|(rel, target)| target.map(|target| (rel, target)))
        .map(|(rel, target)| {
            let target = IriRefBuf::new(target.to_string()).map_err(|_| Unencodable::Header { name: LINK })?;
            Ok(LinkValue::builder(target).rel(rel).build())
        })
        .collect::<Result<Vec<_>, Unencodable>>()?;
    if values.is_empty() {
        return Ok(answer);
    }
    let link = Link::try_from_values(values).map_err(|_| Unencodable::Header { name: LINK })?;
    Ok(answer.with_header(&link))
}

/// The answer with the headers a page or a retrieval holds as `headers`: `NGSILD-EntityMap`, `Preference-Applied`,
/// `NGSILD-Warning`, and the `Content-Range` of a partial answer.
pub(super) fn with_result_headers(answer: EncodedAnswer, headers: &ResultHeaders) -> Result<EncodedAnswer, Unencodable> {
    let answer = answer.with_optional(&headers.entity_map).with_optional(&headers.warnings);
    let answer = match headers.preference_applied {
        Some(version) => answer.with_header(&PreferenceApplied::try_new(version).map_err(|_| Unencodable::Header {
            name: PreferenceApplied::name().clone(),
        })?),
        None => answer,
    };
    Ok(match &headers.coverage {
        Coverage::Whole => answer,
        Coverage::Partial(range) => answer.with_optional(range),
    })
}
