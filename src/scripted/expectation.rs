//! An expectation: an operation, the answers it is given in turn, how many calls it answers and how closely a
//! request must follow it.

use crate::{
    http::ApiEndpoint,
    scripted::{
        Answer,
        Answerable,
        Calls,
        ScriptError,
        Strictness,
        canonical::{CanonicalRequest, path::Root},
        script::rule::Rule,
    },
};

/// An operation a script expects, and the answers it gives it.
///
/// It starts from the operation with [`Expectation::of`], which takes the first answer, and adds
/// [`then`](Self::then) further answers, given in turn, the last one repeating; [`calls`](Self::calls) says how many
/// calls it answers and [`strictness`](Self::strictness) how closely a request must follow the request of the
/// operation. The answers are outcomes of the operation, so an expectation answers only with what its operation reads.
///
/// ```
/// use iri_rs::iri;
/// use ngsi_ld::{
///     http::{BatchOutcome, operation::DeleteEntity},
///     model::{EntityId, ErrorType, ProblemDetails},
///     scripted::{Answer, Calls, Expectation, Strictness},
/// };
///
/// let id = EntityId::from(iri!("urn:ngsi-ld:Vehicle:A4567"));
/// let delete = DeleteEntity::builder().id(&id).build();
/// let gone = ProblemDetails::builder()
///     .error_type(ErrorType::ResourceNotFound)
///     .title("Resource not found")
///     .detail("urn:ngsi-ld:Vehicle:A4567")
///     .build();
/// let expectation = Expectation::of(&delete)
///     .answer(Answer::outcome(BatchOutcome::Done))
///     .then(Answer::problem(gone))
///     .calls(Calls::Exactly(2))
///     .strictness(Strictness::Exact);
/// # let _ = expectation;
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Expectation<'o, O: Answerable> {
    /// The operation.
    operation: &'o O,
    /// The answer of the first call.
    first: Answer<O::Outcome>,
    /// The answers of the following calls, in turn; the last one repeats.
    then: Vec<Answer<O::Outcome>>,
    /// How many calls it answers.
    calls: Calls,
    /// How closely a request must follow the request of the operation.
    strictness: Strictness,
}

impl<'o, O: Answerable> Expectation<'o, O> {
    /// Starts the expectation of `operation`, whose builder takes its first answer.
    pub const fn of(operation: &'o O) -> ExpectationBuilder<'o, O> {
        ExpectationBuilder { operation }
    }

    /// Adds `answer`, given after the answers before it; the last answer repeats.
    #[must_use]
    pub fn then(mut self, answer: Answer<O::Outcome>) -> Expectation<'o, O> {
        self.then.push(answer);
        self
    }

    /// Answers as many calls as `calls` says: [`Calls::AtLeastOnce`] by default.
    #[must_use]
    pub const fn calls(mut self, calls: Calls) -> Expectation<'o, O> {
        self.calls = calls;
        self
    }

    /// Matches requests as closely as `strictness` says: [`Strictness::Partial`] by default.
    #[must_use]
    pub const fn strictness(mut self, strictness: Strictness) -> Expectation<'o, O> {
        self.strictness = strictness;
        self
    }
}

/// The builder of an [`Expectation`], which takes its first answer: an expectation always has one.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use = "an expectation needs its first answer"]
pub struct ExpectationBuilder<'o, O> {
    /// The operation.
    operation: &'o O,
}

impl<'o, O: Answerable> ExpectationBuilder<'o, O> {
    /// The expectation answering its first call with `answer`.
    #[must_use]
    pub fn answer(self, answer: Answer<O::Outcome>) -> Expectation<'o, O> {
        Expectation {
            operation: self.operation,
            first: answer,
            then: Vec::new(),
            calls: Calls::default(),
            strictness: Strictness::default(),
        }
    }
}

/// An expectation whose operation is erased, rendered when the script is built.
pub(super) trait Compile {
    /// Renders the expectation at `index` through the request pipeline against `endpoint`, whose root is `root`, and
    /// writes its answers.
    fn compile(&self, endpoint: &ApiEndpoint, root: &Root, index: usize) -> Result<Rule, ScriptError>;
}

impl<O: Answerable> Compile for Expectation<'_, O> {
    fn compile(&self, endpoint: &ApiEndpoint, root: &Root, index: usize) -> Result<Rule, ScriptError> {
        let request = self.operation.to_request(endpoint).map_err(|source| ScriptError::Request { index, source })?;
        let first = self.first.encode(self.operation, &request, index)?;
        let then = self
            .then
            .iter()
            .map(|answer| answer.encode(self.operation, &request, index))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Rule::new(
            index,
            CanonicalRequest::expected(&request, root, self.operation.implied_members()),
            &request,
            self.calls,
            self.strictness,
            first,
            then,
        ))
    }
}
