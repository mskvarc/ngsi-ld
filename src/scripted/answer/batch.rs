//! The answer of an operation on whole entities (NGSI-LD clauses 6.4.3.3, 6.5.3.2 to 6.5.3.4, 6.16.3.1, 6.17.3.1 and
//! 6.31.3.1, ETSI TS 104 176 clause 7.6.3.2) and of Purge Snapshots: 204 when everything was done, 207 with the result
//! entity by entity otherwise.

use crate::{
    http::{
        BatchOutcome,
        operation::{
            BatchDelete,
            BatchMerge,
            BatchUpdate,
            DeleteEntity,
            MergeEntity,
            MergeSimplifiedEntity,
            PurgeEntities,
            PurgeSnapshots,
            ReplaceEntity,
            SetAttributeValue,
        },
    },
    model::Completeness,
    scripted::answer::encoded::EncodedAnswer,
};
use http::StatusCode;

/// The answer of `outcome`.
fn encode(outcome: &BatchOutcome) -> EncodedAnswer {
    match outcome {
        BatchOutcome::Done => EncodedAnswer::empty(StatusCode::NO_CONTENT),
        BatchOutcome::Partial(result) => EncodedAnswer::multi_status(&result.render()),
    }
}

answerable!(
    infallible encode =>
    [] SetAttributeValue<'_>,
    [] PurgeEntities<'_>,
    [C: Completeness] MergeEntity<'_, C>,
    [] MergeSimplifiedEntity<'_>,
    [] ReplaceEntity<'_>,
    [] DeleteEntity<'_>,
    [] PurgeSnapshots<'_>,
    [] BatchDelete<'_>,
    [] BatchUpdate<'_>,
    [] BatchMerge<'_>,
);
