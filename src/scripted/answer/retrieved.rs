//! The answer of a retrieval: one entity or the entities of a flattened join, a temporal evolution, an attribute, its
//! value, or a created entity map (NGSI-LD clauses 6.5.3.1, 6.19.3.1, 6.34.3 and 6.35.3, ETSI TS 104 176 clauses
//! 6.4.7.3 and 10.4.4.5).

use crate::{
    http::{
        Retrieved,
        headers::RelationType,
        operation::{
            Aggregated,
            CreateEntityMap,
            CreateTemporalEntityMap,
            Flattened,
            InlineJoin,
            IntervalRequest,
            NormalizedTemporal,
            Operation,
            RetrieveAttribute,
            RetrieveAttributeValue,
            RetrieveEntity,
            RetrieveTemporalEvolution,
            SimplifiedTemporal,
        },
    },
    model::{
        Attribute,
        AttributeDocument,
        Completeness,
        Lossless,
        Output,
        RawJson,
        evolution::{AggregatedTemporalEntity, SimplifiedTemporalEntity, TemporalEntity},
    },
    registration::EntityMap,
    scripted::{
        Answerable,
        answer::{
            context::Compacted,
            encoded::{EncodedAnswer, Unencodable},
            rendering::Rendered,
            result_headers::{with_links, with_result_headers},
        },
    },
    seal::Seal,
};

/// The answer of `retrieved`, whose body `body` holds, with the links to the neighbouring pages of its attribute
/// instances and its headers.
fn encode<T>(retrieved: &Retrieved<T>, body: Compacted) -> Result<EncodedAnswer, Unencodable> {
    let answer = EncodedAnswer::compacted(retrieved.status(), body);
    let answer = with_links(
        answer,
        [
            (RelationType::IntervalAfter, retrieved.interval_after()),
            (RelationType::IntervalBefore, retrieved.interval_before()),
        ],
    )?;
    with_result_headers(answer, retrieved.result_headers())
}

/// The answer of `retrieved`, one entity an operation reads in the representation `format` asks for.
fn encode_one<I: Rendered<F>, F: Copy>(retrieved: &Retrieved<I>, format: F) -> Result<EncodedAnswer, Unencodable> {
    encode(retrieved, retrieved.body().render_one(format))
}

impl<'a, F: Copy, C, I: Rendered<F>> Answerable for RetrieveEntity<'a, F, Option<InlineJoin>, C>
where
    RetrieveEntity<'a, F, Option<InlineJoin>, C>: Operation<Outcome = Retrieved<I>>,
{
    fn encode_outcome(&self, _: Seal, retrieved: &Retrieved<I>) -> Result<EncodedAnswer, Unencodable> {
        encode_one(retrieved, self.format)
    }
}

// A flattened join answers with an array of entities (clause 4.5.23.3).
impl<'a, F: Copy, C, I: Rendered<F>> Answerable for RetrieveEntity<'a, F, Flattened, C>
where
    RetrieveEntity<'a, F, Flattened, C>: Operation<Outcome = Retrieved<Vec<I>>>,
{
    fn encode_outcome(&self, _: Seal, retrieved: &Retrieved<Vec<I>>) -> Result<EncodedAnswer, Unencodable> {
        encode(retrieved, I::render_list(retrieved.body(), None, self.format)?)
    }
}

impl<'a, F: Copy, C, I: Rendered<F>> Answerable for RetrieveTemporalEvolution<'a, F, C>
where
    RetrieveTemporalEvolution<'a, F, C>: Operation<Outcome = Retrieved<I>>,
{
    fn encode_outcome(&self, _: Seal, retrieved: &Retrieved<I>) -> Result<EncodedAnswer, Unencodable> {
        encode_one(retrieved, self.format)
    }
}

impl<C: Completeness> Answerable for IntervalRequest<'_, TemporalEntity<Output, C>>
where
    Self: Operation<Outcome = Retrieved<TemporalEntity<Output, C>>>,
{
    fn encode_outcome(&self, _: Seal, retrieved: &Retrieved<TemporalEntity<Output, C>>) -> Result<EncodedAnswer, Unencodable> {
        encode_one(retrieved, NormalizedTemporal)
    }
}

impl<C: Completeness> Answerable for IntervalRequest<'_, SimplifiedTemporalEntity<C>>
where
    Self: Operation<Outcome = Retrieved<SimplifiedTemporalEntity<C>>>,
{
    fn encode_outcome(&self, _: Seal, retrieved: &Retrieved<SimplifiedTemporalEntity<C>>) -> Result<EncodedAnswer, Unencodable> {
        encode_one(retrieved, SimplifiedTemporal)
    }
}

impl<C: Completeness> Answerable for IntervalRequest<'_, AggregatedTemporalEntity<C>>
where
    Self: Operation<Outcome = Retrieved<AggregatedTemporalEntity<C>>>,
{
    fn encode_outcome(&self, _: Seal, retrieved: &Retrieved<AggregatedTemporalEntity<C>>) -> Result<EncodedAnswer, Unencodable> {
        encode_one(retrieved, Aggregated)
    }
}

// Retrieve Attribute reads its answer in normalized representation.
impl Answerable for RetrieveAttribute<'_> {
    fn encode_outcome(&self, _: Seal, retrieved: &Retrieved<AttributeDocument<Attribute<Output>>>) -> Result<EncodedAnswer, Unencodable> {
        encode(retrieved, Compacted::Documents(retrieved.body().render(Lossless::Normalized)))
    }
}

impl Answerable for RetrieveAttributeValue<'_> {
    fn encode_outcome(&self, _: Seal, retrieved: &Retrieved<RawJson>) -> Result<EncodedAnswer, Unencodable> {
        // The answer owns the value it writes, and the outcome keeps its own.
        encode(retrieved, Compacted::Closed(retrieved.body().clone()))
    }
}

impl Answerable for CreateEntityMap<'_> {
    fn encode_outcome(&self, _: Seal, retrieved: &Retrieved<EntityMap>) -> Result<EncodedAnswer, Unencodable> {
        encode(retrieved, Compacted::Documents(retrieved.body().render()))
    }
}

impl Answerable for CreateTemporalEntityMap<'_> {
    fn encode_outcome(&self, _: Seal, retrieved: &Retrieved<EntityMap>) -> Result<EncodedAnswer, Unencodable> {
        encode(retrieved, Compacted::Documents(retrieved.body().render()))
    }
}
