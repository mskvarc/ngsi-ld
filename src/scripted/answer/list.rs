//! The answer of a retrieval of a list of documents (NGSI-LD Tables 6.25.3.1-2, 6.27.3.1-2 and 6.29.3.2-2): 200 with
//! the JSON array of the documents.

use crate::{
    http::operation::{ListContextDetails, ListContexts, RetrieveAttributeDetails, RetrieveEntityTypeDetails},
    model::{
        ContextMetadata,
        NgsiLdMediaType,
        RawJson,
        discovery::{AttributeDetails, EntityTypeDetails},
    },
    scripted::answer::{context::Compacted, encoded::EncodedAnswer},
};
use http::StatusCode;
use jstrict::Value as Json;
use url::Url;

/// The answer holding the JSON array of the documents `items`, whose terms are compacted with an `@context` (clause
/// 6.3.6).
fn documents(items: impl IntoIterator<Item = RawJson>) -> EncodedAnswer {
    EncodedAnswer::compacted(StatusCode::OK, Compacted::Documents(RawJson::array(items)))
}

answerable!(infallible |types: &Vec<EntityTypeDetails>| documents(types.iter().map(EntityTypeDetails::render)) => [] RetrieveEntityTypeDetails);
answerable!(infallible |attributes: &Vec<AttributeDetails>| documents(attributes.iter().map(AttributeDetails::render)) => [] RetrieveAttributeDetails);

// The metadata of a stored `@context` has no place for an `@context` member (clause 5.13.3.5).
answerable!(
    infallible |contexts: &Vec<ContextMetadata>| EncodedAnswer::compacted(
        StatusCode::OK,
        Compacted::Closed(RawJson::array(contexts.iter().map(ContextMetadata::render))),
    ) =>
    [] ListContextDetails,
);

// The list of the URLs of the stored contexts holds no term, so it carries no `Link`.
answerable!(
    infallible |urls: &Vec<Url>| EncodedAnswer::json(
        StatusCode::OK,
        &RawJson::from_json(Json::Array(urls.iter().map(|url| Json::from(url.as_str())).collect())),
        NgsiLdMediaType::Json,
    ) =>
    [] ListContexts,
);
