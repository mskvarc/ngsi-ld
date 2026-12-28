//! Walking the pages of a query by their offset, each page starting before the end of the last one (NGSI-LD clause
//! 5.5.9.2).

use crate::{
    client::{
        Answering,
        ClientError,
        Transport,
        pages::{
            overlap::{NoOverlap, Overlap},
            paged_query::PagedQuery,
        },
        route::Route,
    },
    http::{Page, operation::ArgumentError},
    model::{EntityId, Tenant},
    query::Join,
    seal::Seal,
};

/// The fewest entities a page needs to share one with the page before it and to bring another.
const SMALLEST_LIMIT: u32 = 2;

/// A walk over the pages of one query, whose items are of type `I`.
#[derive(Debug)]
pub(super) struct OverlappingPages<'c, I> {
    /// The query, ordered by `id`.
    query: Box<dyn PagedQuery<I> + 'c>,
    /// The id of an item.
    id: fn(&I) -> &EntityId,
    /// The tenant of the query; `None` is the client's.
    tenant: Option<&'c Tenant>,
    /// How far the walk has come.
    overlap: Overlap,
}

impl<'c, I> OverlappingPages<'c, I> {
    /// The walk over the pages of `query` on `tenant`, whose items `id` names.
    ///
    /// Refuses a query whose pages cannot overlap: one of single entities, and one with a flat join, which appends
    /// linked entities to the ones the query matched (clause 4.5.23.3), out of their order and beyond the limit.
    pub(super) fn try_new(
        query: impl PagedQuery<I> + 'c,
        id: fn(&I) -> &EntityId,
        tenant: Option<&'c Tenant>,
    ) -> Result<OverlappingPages<'c, I>, ArgumentError> {
        if query.limit().is_some_and(|limit| limit < SMALLEST_LIMIT) {
            return Err(ArgumentError::OverlappingPagesOfOne);
        }
        if query.join() == Some(Join::Flat) {
            return Err(ArgumentError::OverlappingFlatJoin);
        }
        Ok(OverlappingPages {
            overlap: Overlap::new(query.limit()),
            query: Box::new(query),
            id,
            tenant,
        })
    }

    /// The following page that holds an entity no page before it held, requested through `route`; `None` when every
    /// entity was handed out.
    ///
    /// The walk moves on once a page is read, so a page whose request failed or was dropped is still the following one.
    pub(super) async fn next<T: Transport, M: Answering>(&mut self, route: &Route<'_, T, M>) -> Option<Result<M::Answer<Page<I>>, ClientError<T::Error>>> {
        while let Some(offset) = self.overlap.offset() {
            let answer = match route.send_selection(&*self.query.operation_at(offset), self.tenant).await {
                Ok(answer) => answer,
                Err(error) => return Some(Err(error)),
            };
            let (page, capture) = M::split(Seal::new(), answer);
            match self.overlap.read(page, self.id) {
                Ok(Some(page)) => return Some(Ok(M::answer(Seal::new(), page, capture))),
                Ok(None) => {}
                Err(NoOverlap) => return Some(Err(ClientError::NoOverlap)),
            }
        }
        None
    }
}
