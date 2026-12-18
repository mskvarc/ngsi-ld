//! The answer of Create or Update Temporal Evolution of an Entity (NGSI-LD clause 6.18.3.1): 201 with the
//! `Location` of the evolution it created, or 204 when it updated one.

use crate::{
    http::{
        TemporalUpsertOutcome,
        operation::{CreateOrUpdateSimplifiedTemporalEvolution, CreateOrUpdateTemporalEvolution},
    },
    scripted::answer::encoded::{EncodedAnswer, Unencodable},
};
use http::StatusCode;

/// The answer of `outcome`.
fn encode(outcome: &TemporalUpsertOutcome) -> Result<EncodedAnswer, Unencodable> {
    match outcome {
        TemporalUpsertOutcome::Created { location } => EncodedAnswer::empty(StatusCode::CREATED).with_location(location),
        TemporalUpsertOutcome::Updated => Ok(EncodedAnswer::empty(StatusCode::NO_CONTENT)),
    }
}

answerable!(
    encode =>
    [] CreateOrUpdateTemporalEvolution<'_>,
    [] CreateOrUpdateSimplifiedTemporalEvolution<'_>,
);
