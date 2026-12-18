//! The answer of an operation on attributes (NGSI-LD clauses 6.6.3 and 6.7.3): 204 when every attribute was changed,
//! 207 with the attributes changed and those not otherwise.

use crate::{
    http::{
        UpdateOutcome,
        operation::{AppendAttributes, DeleteAttribute, PartialAttributeUpdate, ReplaceAttribute, UpdateAttributes},
    },
    model::Completeness,
    scripted::answer::encoded::EncodedAnswer,
};
use http::StatusCode;

/// The answer of `outcome`.
fn encode(outcome: &UpdateOutcome) -> EncodedAnswer {
    match outcome {
        UpdateOutcome::Done => EncodedAnswer::empty(StatusCode::NO_CONTENT),
        UpdateOutcome::Partial(result) => EncodedAnswer::multi_status(&result.render()),
    }
}

answerable!(
    infallible encode =>
    [C: Completeness] UpdateAttributes<'_, C>,
    [C: Completeness] AppendAttributes<'_, C>,
    [] PartialAttributeUpdate<'_>,
    [] DeleteAttribute<'_>,
    [] ReplaceAttribute<'_>,
);
