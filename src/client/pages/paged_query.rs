//! The queries whose pages a walk asks for by their offset.

use crate::{
    http::{Page, operation::SnapshotOperation},
    query::Join,
};
use std::fmt::Debug;

/// A query with its arguments built, whose pages hold items of type `I`.
pub(in crate::client) trait PagedQuery<I>: Debug + Send + Sync {
    /// The operation that asks for the page the caller chose.
    fn operation(&self) -> impl SnapshotOperation<Outcome = Page<I>> + Send + Sync
    where
        Self: Sized;

    /// The operation that asks for the page at `offset`.
    fn operation_at(&self, offset: u32) -> Box<dyn SnapshotOperation<Outcome = Page<I>> + Send + Sync + '_>;

    /// The page size asked for (NGSI-LD clause 6.3.10).
    fn limit(&self) -> Option<u32>;

    /// The linked entity retrieval asked for (clause 4.5.23); a temporal query has none.
    fn join(&self) -> Option<Join>;
}
