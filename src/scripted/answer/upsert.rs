//! The answer of Batch Entity Upsert (NGSI-LD clause 6.15.3.1): 201 with the ids of the created entities, 204 when
//! every entity was updated, or 207 with the result entity by entity.

use crate::{
    http::{UpsertOutcome, operation::BatchUpsert},
    scripted::answer::{batch_create::created, encoded::EncodedAnswer},
};
use http::StatusCode;

/// The answer of `outcome`.
fn encode(outcome: &UpsertOutcome) -> EncodedAnswer {
    match outcome {
        UpsertOutcome::Created(ids) => created(ids),
        UpsertOutcome::Updated => EncodedAnswer::empty(StatusCode::NO_CONTENT),
        UpsertOutcome::Partial(result) => EncodedAnswer::multi_status(&result.render()),
    }
}

answerable!(infallible encode => [] BatchUpsert<'_>);
