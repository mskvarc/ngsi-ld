//! Why a script could not be built.

use crate::{
    http::{RequestError, ResponseError},
    model::ErrorType,
};
use http::{HeaderName, StatusCode};

/// Why [`Script::builder`](crate::scripted::Script::builder) could not build a script.
///
/// Every variant names the expectation at fault by its position in the script, the first being 0.
///
/// The enum is `#[non_exhaustive]`: new kinds of answer bring new ways to be invalid.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ScriptError {
    /// The operation of an expectation refused to build its request, such as a query with `limit=0` and no `count`
    /// (clause 6.3.13).
    #[error("expectation {index} cannot build its request")]
    Request {
        /// The position of the expectation.
        index: usize,
        /// Why.
        #[source]
        source: RequestError,
    },
    /// An outcome answers a status its operation does not define, such as a page answering Query Entities with 206.
    #[error("expectation {index} answers {status}, which its operation does not define")]
    Status {
        /// The position of the expectation.
        index: usize,
        /// The status of the outcome.
        status: StatusCode,
    },
    /// A problem whose type maps to no status (Table 6.3.2-1 maps none to `Conflict` and to a type outside Table
    /// 5.5.2-1) and whose `status` member is not a client or server error status, 400 to 599.
    #[error("the problem answered by expectation {index} has no status")]
    ProblemStatus {
        /// The position of the expectation.
        index: usize,
        /// The type of the problem.
        error_type: Option<ErrorType>,
    },
    /// An answer holds a header value that cannot be carried in a header field, such as a `Location` holding
    /// characters outside ASCII.
    #[error("the answer of expectation {index} cannot carry its {name} header")]
    Header {
        /// The position of the expectation.
        index: usize,
        /// The header.
        name: HeaderName,
    },
    /// A page of `GeoJSON` Features one of which carries an `@context` of its own, beside its other members or in its
    /// `properties`: the Features of a `FeatureCollection` carry none (clause 4.5.16.3).
    #[error("the page answered by expectation {index} holds a Feature carrying its own @context")]
    FeatureContext {
        /// The position of the expectation.
        index: usize,
    },
    /// An outcome that its operation does not read back from its answer, with the `@context` of its body in a `Link`
    /// or in the body as a request may ask (clauses 6.3.4 and 6.3.6), so it cannot be answered as it is.
    #[error("the answer of expectation {index} does not read back as an outcome of its operation")]
    Unreadable {
        /// The position of the expectation.
        index: usize,
        /// Why the operation could not read the answer, boxed to keep the error small.
        #[source]
        source: Box<ResponseError>,
    },
}
