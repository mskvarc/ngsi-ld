//! The answer of Batch Entity Creation (NGSI-LD clause 6.14.3.1): 201 with the ids of the created entities, or 207
//! with the result entity by entity.

use crate::{
    http::{BatchCreateOutcome, operation::BatchCreate},
    model::{EntityId, NgsiLdMediaType, RawJson},
    scripted::answer::encoded::EncodedAnswer,
};
use http::StatusCode;
use jstrict::Value as Json;

/// The answer listing `ids`, the entities a batch created: 201 with the JSON array of the ids, which hold no term and
/// carry no `Link`.
pub(super) fn created(ids: &[EntityId]) -> EncodedAnswer {
    let body = RawJson::from_json(Json::Array(ids.iter().map(|id| Json::from(id.as_str())).collect()));
    EncodedAnswer::json(StatusCode::CREATED, &body, NgsiLdMediaType::Json)
}

/// The answer of `outcome`.
fn encode(outcome: &BatchCreateOutcome) -> EncodedAnswer {
    match outcome {
        BatchCreateOutcome::Created(ids) => created(ids),
        BatchCreateOutcome::Partial(result) => EncodedAnswer::multi_status(&result.render()),
    }
}

answerable!(infallible encode => [] BatchCreate<'_>);
