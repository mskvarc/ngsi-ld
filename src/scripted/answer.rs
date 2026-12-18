//! What an expectation answers, and how each kind of outcome is written as the response its operation reads it
//! from.
//!
//! Each kind of outcome has its file, which writes it and implements [`Answerable`] for the operations that answer
//! with it.

use crate::{
    http::{ResponseContext, ResponseError, operation::Operation},
    model::ProblemDetails,
    scripted::{
        Answerable,
        ScriptError,
        UncheckedAnswer,
        answer::{
            context::Placement,
            encoded::{EncodedAnswer, Unencodable},
        },
    },
    seal::Seal,
};
use bytes::Bytes;
use http::Request;
use std::time::Duration;
use strum::IntoEnumIterator;

/// Implements [`Answerable`] for each operation, whose outcome `encode` writes; `infallible` marks an `encode` that
/// cannot fail and returns the answer itself. Each operation is written with its generic parameters and their bounds
/// in brackets, empty for none.
macro_rules! answerable {
    (infallible $encode:expr => $([$($generics:tt)*] $operation:ty),+ $(,)?) => {
        $(
            impl<$($generics)*> $crate::scripted::Answerable for $operation {
                fn encode_outcome(
                    &self,
                    _: $crate::seal::Seal,
                    outcome: &Self::Outcome,
                ) -> Result<$crate::scripted::answer::encoded::EncodedAnswer, $crate::scripted::answer::encoded::Unencodable> {
                    let encode = $encode;
                    Ok(encode(outcome))
                }
            }
        )+
    };
    ($encode:expr => $([$($generics:tt)*] $operation:ty),+ $(,)?) => {
        $(
            impl<$($generics)*> $crate::scripted::Answerable for $operation {
                fn encode_outcome(
                    &self,
                    _: $crate::seal::Seal,
                    outcome: &Self::Outcome,
                ) -> Result<$crate::scripted::answer::encoded::EncodedAnswer, $crate::scripted::answer::encoded::Unencodable> {
                    let encode = $encode;
                    encode(outcome)
                }
            }
        )+
    };
}

mod batch;
mod batch_create;
mod context;
mod create;
mod document;
pub(super) mod encoded;
mod head;
mod list;
mod no_content;
mod page;
pub(super) mod problem;
mod rendering;
mod resource_created;
mod result_headers;
mod retrieved;
mod temporal_upsert;
pub(super) mod unchecked;
mod update;
mod upsert;

/// What an expectation answers: an outcome of its operation, a problem, or an answer outside the specification, given
/// at once or [`delayed`](Self::delayed).
///
/// `T` is the outcome of the operation, so an expectation is answered only with what its operation reads:
/// answering Query Entities with the outcome of Create Entity does not compile.
///
/// ```
/// use ngsi_ld::{
///     http::BatchOutcome,
///     model::{ErrorType, ProblemDetails},
///     scripted::Answer,
/// };
/// use std::time::Duration;
///
/// let done = Answer::outcome(BatchOutcome::Done);
/// let missing = Answer::<BatchOutcome>::problem(
///     ProblemDetails::builder()
///         .error_type(ErrorType::ResourceNotFound)
///         .title("Resource not found")
///         .detail("urn:ngsi-ld:Vehicle:B9211")
///         .build(),
/// );
/// let late = Answer::outcome(BatchOutcome::Done).delayed(Duration::from_secs(3));
/// # let _ = (done, missing, late);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Answer<T> {
    /// The answer.
    reply: Reply<T>,
    /// How long a server waits before it gives the answer.
    delay: Duration,
}

/// The three kinds of answer.
#[derive(Debug, Clone, PartialEq)]
enum Reply<T> {
    /// An outcome of the operation.
    Outcome(T),
    /// A problem.
    Problem(ProblemDetails),
    /// An answer outside the specification.
    Unchecked(UncheckedAnswer),
}

impl<T> Answer<T> {
    /// Answers with `outcome`, written as the inverse of how the operation reads it: the status, body and headers the
    /// operation reads `outcome` back from, but for what a read takes from elsewhere than the answer, for the `Link`
    /// lines a page could not read, and for the `@context` an answer gives a document of its body, as the
    /// [`scripted`](crate::scripted) namespace lists. A page of `GeoJSON` Features one of which carries an `@context`
    /// of its own is refused when the script is built.
    #[must_use]
    pub const fn outcome(outcome: T) -> Answer<T> {
        Answer::at_once(Reply::Outcome(outcome))
    }

    /// Answers with the problem `details` (NGSI-LD clause 6.3.3), as `application/json` and with no `Link`.
    ///
    /// Its status is the `status` member of `details` when that is a client or server error status, 400 to 599, as the
    /// member states the status of the answer that carries it (IETF RFC 9457 section 3.1.2), or else the one Table
    /// 6.3.2-1 gives the type of the problem; a problem with neither is refused when the script is built. The body is
    /// `details` as given; an answer to a HEAD request has none.
    #[must_use]
    pub const fn problem(details: ProblemDetails) -> Answer<T> {
        Answer::at_once(Reply::Problem(details))
    }

    /// Answers with `answer` as it is, unchecked against the specification.
    #[must_use]
    pub const fn unchecked(answer: UncheckedAnswer) -> Answer<T> {
        Answer::at_once(Reply::Unchecked(answer))
    }

    /// The answer given once `delay` has passed since its request arrived, when a `Server` serves the script: an
    /// answer that arrives late, or one a client stops waiting for.
    /// [`Script::respond`](crate::scripted::Script::respond), and a client sending through the script as its transport,
    /// get it at once.
    ///
    /// A server waits on the timer of the Tokio runtime it runs on, which must have its timer enabled, as
    /// `#[tokio::main]` and `#[tokio::test]` do.
    #[must_use]
    pub const fn delayed(mut self, delay: Duration) -> Answer<T> {
        self.delay = delay;
        self
    }

    /// `reply`, given at once.
    const fn at_once(reply: Reply<T>) -> Answer<T> {
        Answer { reply, delay: Duration::ZERO }
    }
}

impl<T> Answer<T> {
    /// The answer of the expectation at `index`, whose operation is `operation` and whose request is `request`.
    ///
    /// An outcome is read back by its operation, which refuses a status it does not define and an outcome it would not
    /// read from its own answer.
    pub(crate) fn encode<O: Answerable<Outcome = T>>(&self, operation: &O, request: &Request<Bytes>, index: usize) -> Result<EncodedAnswer, ScriptError> {
        let answer = match &self.reply {
            Reply::Outcome(outcome) => {
                let answer = operation.encode_outcome(Seal::new(), outcome).map_err(|error| refusal(error, index))?;
                read_back(operation, request, &answer, index)?;
                answer
            }
            Reply::Problem(details) => problem::encode(details).ok_or_else(|| ScriptError::ProblemStatus {
                index,
                // The error owns the type it names, and the answer keeps its own.
                error_type: details.error_type.clone(),
            })?,
            Reply::Unchecked(answer) => answer.encode().map_err(|name| ScriptError::Header { index, name })?,
        };
        Ok(answer.with_delay(self.delay))
    }
}

/// The refusal of the answer of the expectation at `index`, which cannot be written for `error`.
fn refusal(error: Unencodable, index: usize) -> ScriptError {
    match error {
        Unencodable::Header { name } => ScriptError::Header { index, name },
        Unencodable::FeatureContext => ScriptError::FeatureContext { index },
    }
}

/// Checks that `operation` reads an outcome back from `answer`, its answer to `request`, whichever placement of the
/// `@context` of its body a request asks for with its `Accept` or its `Prefer`.
fn read_back<O: Operation>(operation: &O, request: &Request<Bytes>, answer: &EncodedAnswer, index: usize) -> Result<(), ScriptError> {
    let status = answer.status();
    if status.is_client_error() || status.is_server_error() {
        return Err(ScriptError::Status { index, status });
    }
    Placement::iter().try_for_each(
        |placement| match operation.decode(&ResponseContext::new(request), answer.respond_with(request, placement)) {
            Ok(_) => Ok(()),
            Err(ResponseError::UnexpectedStatus { status, .. }) => Err(ScriptError::Status { index, status }),
            Err(
                error @ (ResponseError::Problem { .. }
                | ResponseError::Status { .. }
                | ResponseError::NotAcceptable { .. }
                | ResponseError::Header { .. }
                | ResponseError::Body { .. }),
            ) => Err(ScriptError::Unreadable {
                index,
                source: Box::new(error),
            }),
        },
    )
}
