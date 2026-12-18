//! The answer of Create Entity (NGSI-LD clause 6.4.3.1): 201 with the `Location` of the entity, or 207 with it and
//! the result of the distributed part of the operation.

use crate::{
    http::{CreateOutcome, operation::CreateEntity},
    scripted::answer::encoded::{EncodedAnswer, Unencodable},
};
use http::StatusCode;

/// The answer of `outcome`.
fn encode(outcome: &CreateOutcome) -> Result<EncodedAnswer, Unencodable> {
    match outcome {
        CreateOutcome::Created { location } => EncodedAnswer::empty(StatusCode::CREATED).with_location(location),
        CreateOutcome::PartiallyCreated { location, result } => EncodedAnswer::multi_status(&result.render()).with_location(location),
    }
}

answerable!(encode => [] CreateEntity<'_>);
