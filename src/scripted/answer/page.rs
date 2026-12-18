//! The answer of a query: one page of its results (NGSI-LD clauses 6.3.10, 6.3.13, 6.4.3.2, 6.8.3.2, 6.10.3.2,
//! 6.12.3.2 and 6.18.3.2).

use crate::{
    http::{
        Page,
        headers::{NgsiLdResultsCount, RelationType},
        operation::{
            Aggregated,
            GeoJson,
            NormalizedTemporal,
            Operation,
            PageRequest,
            QueryEntities,
            QueryRegistrations,
            QuerySubscriptions,
            QueryTemporalEvolution,
            Simplified,
            SimplifiedTemporal,
            subscription::resource::SubscriptionResource,
        },
    },
    model::{
        Entity,
        Feature,
        Lossless,
        Output,
        Projected,
        RawJson,
        SimplifiedEntity,
        evolution::{AggregatedTemporalEntity, SimplifiedTemporalEntity, TemporalEntity},
    },
    registration::CSourceRegistration,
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
    subscription::Subscription,
};

/// The answer of `page`, whose items `body` holds.
///
/// The links of the page are absolute; the `Link` lines the page could not read are not written.
fn encode<T>(page: &Page<T>, body: Compacted) -> Result<EncodedAnswer, Unencodable> {
    let answer = EncodedAnswer::compacted(page.status(), body);
    let answer = match page.total() {
        Some(total) => answer.with_header(&NgsiLdResultsCount::new(total)),
        None => answer,
    };
    let answer = with_links(
        answer,
        [
            (RelationType::First, page.first()),
            (RelationType::Prev, page.prev()),
            (RelationType::Next, page.next()),
            (RelationType::Last, page.last()),
            (RelationType::IntervalAfter, page.interval_after()),
            (RelationType::IntervalBefore, page.interval_before()),
        ],
    )?;
    with_result_headers(answer, page.result_headers())
}

/// The answer of `page`, whose items an operation reads in the representation `format` asks for.
fn encode_rendered<I: Rendered<F>, F: Copy>(page: &Page<I>, format: F) -> Result<EncodedAnswer, Unencodable> {
    encode(page, I::render_list(page.items(), page.context(), format)?)
}

/// The answer of `page`, whose items are documents each writes with `render`, in a JSON array.
fn encode_documents<T>(page: &Page<T>, render: impl Fn(&T) -> RawJson) -> Result<EncodedAnswer, Unencodable> {
    encode(page, Compacted::Documents(RawJson::array(page.items().iter().map(render))))
}

impl<'a, F: Copy, C, I: Rendered<F>> Answerable for QueryEntities<'a, F, C>
where
    QueryEntities<'a, F, C>: Operation<Outcome = Page<I>>,
{
    fn encode_outcome(&self, _: Seal, page: &Page<I>) -> Result<EncodedAnswer, Unencodable> {
        encode_rendered(page, self.format)
    }
}

impl<'a, F: Copy, C, I: Rendered<F>> Answerable for QueryTemporalEvolution<'a, F, C>
where
    QueryTemporalEvolution<'a, F, C>: Operation<Outcome = Page<I>>,
{
    fn encode_outcome(&self, _: Seal, page: &Page<I>) -> Result<EncodedAnswer, Unencodable> {
        encode_rendered(page, self.format)
    }
}

impl<K: SubscriptionResource> Answerable for QuerySubscriptions<K> {
    fn encode_outcome(&self, _: Seal, page: &Page<Subscription<Output, K>>) -> Result<EncodedAnswer, Unencodable> {
        encode_documents(page, Subscription::render)
    }
}

impl Answerable for QueryRegistrations<'_> {
    fn encode_outcome(&self, _: Seal, page: &Page<CSourceRegistration<Output>>) -> Result<EncodedAnswer, Unencodable> {
        encode_documents(page, CSourceRegistration::render)
    }
}

impl<K: SubscriptionResource> Answerable for PageRequest<'_, Subscription<Output, K>> {
    fn encode_outcome(&self, _: Seal, page: &Page<Subscription<Output, K>>) -> Result<EncodedAnswer, Unencodable> {
        encode_documents(page, Subscription::render)
    }
}

impl Answerable for PageRequest<'_, CSourceRegistration<Output>> {
    fn encode_outcome(&self, _: Seal, page: &Page<CSourceRegistration<Output>>) -> Result<EncodedAnswer, Unencodable> {
        encode_documents(page, CSourceRegistration::render)
    }
}

/// Implements [`Answerable`] for the request of a page a query of entities or of their temporal evolution links, whose
/// items are written in `format`. The request does not know the representation of a query of entities, and the
/// concise reader of the page also reads normalized entities (clause 4.5.2.3), so lossless entities are written
/// normalized; the link of a temporal page carries the `format` of its query, which the request reads it in.
macro_rules! linked_page {
    ($item:ty, $format:expr) => {
        impl Answerable for PageRequest<'_, $item> {
            fn encode_outcome(&self, _: Seal, page: &Page<$item>) -> Result<EncodedAnswer, Unencodable> {
                encode_rendered(page, $format)
            }
        }
    };
}

linked_page!(Entity<Output>, Lossless::Normalized);
linked_page!(SimplifiedEntity, Simplified);
linked_page!(Entity<Output, Projected>, Lossless::Normalized);
linked_page!(SimplifiedEntity<Projected>, Simplified);
linked_page!(
    Feature<Entity<Output>>,
    GeoJson {
        form: Lossless::Normalized,
        geometry_property: None,
    }
);
linked_page!(
    Feature<SimplifiedEntity>,
    GeoJson {
        form: Simplified,
        geometry_property: None,
    }
);
linked_page!(TemporalEntity<Output>, NormalizedTemporal);
linked_page!(TemporalEntity<Output, Projected>, NormalizedTemporal);
linked_page!(SimplifiedTemporalEntity, SimplifiedTemporal);
linked_page!(SimplifiedTemporalEntity<Projected>, SimplifiedTemporal);
linked_page!(AggregatedTemporalEntity, Aggregated);
linked_page!(AggregatedTemporalEntity<Projected>, Aggregated);
