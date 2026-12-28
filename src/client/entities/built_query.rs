//! Query Entities with its arguments built (NGSI-LD clause 5.7.2).

use crate::{
    client::{arguments::SelectionArguments, pages::paged_query::PagedQuery},
    http::{
        Page,
        operation::{EntityMapRequest, QueryEntities, QueryMethod, RepresentationSpelling, ResultsCount, SnapshotOperation, SystemAttributes},
    },
    model::{AttributeName, DatasetId, EntityId},
    query::{EntitySelector, EntitySplitting, IdPattern, Join, Locality, ordering::EntityOrdering},
};
use std::{fmt::Debug, num::NonZeroU32};

/// The arguments of a Query Entities, built: what [`QueryEntities`] borrows, held for as long as pages are asked for.
///
/// `F` is the representation asked for, and `C` what the entities hold of their `id` and `type`.
#[derive(Debug)]
pub(super) struct BuiltEntityQuery<'a, F, C> {
    /// The query-language arguments.
    pub(super) selection: SelectionArguments,
    /// `id`.
    pub(super) ids: Vec<EntityId>,
    /// `idPattern`.
    pub(super) id_pattern: Option<IdPattern>,
    /// Further entity selectors (clause 5.2.33).
    pub(super) selectors: Vec<EntitySelector>,
    /// `attrs`.
    pub(super) attrs: Vec<AttributeName>,
    /// `expandValues`.
    pub(super) expand_values: Vec<AttributeName>,
    /// `jsonKeys`.
    pub(super) json_keys: Vec<AttributeName>,
    /// `datasetId`.
    pub(super) dataset_ids: Vec<DatasetId>,
    /// `join`.
    pub(super) join: Option<Join>,
    /// `joinLevel`.
    pub(super) join_level: Option<NonZeroU32>,
    /// `containedBy`.
    pub(super) contained_by: Vec<EntityId>,
    /// `orderBy` and the parameters that complete it.
    pub(super) ordering: Option<EntityOrdering>,
    /// `splitEntities`.
    pub(super) split_entities: EntitySplitting,
    /// The entity map to use or to return.
    pub(super) entity_map: Option<&'a EntityMapRequest>,
    /// `options=sysAttrs`.
    pub(super) system_attributes: SystemAttributes,
    /// `limit`.
    pub(super) limit: Option<u32>,
    /// `offset`.
    pub(super) offset: Option<u32>,
    /// `count`.
    pub(super) count: ResultsCount,
    /// `local`.
    pub(super) locality: Locality,
    /// The binding used.
    pub(super) method: QueryMethod,
    /// How the representation is written.
    pub(super) spelling: RepresentationSpelling,
    /// The representation asked for.
    pub(super) format: F,
    /// What the entities hold of their `id` and `type`.
    pub(super) completeness: C,
}

impl<F: Copy, C: Copy> BuiltEntityQuery<'_, F, C> {
    /// The operation the arguments make.
    fn query_entities(&self) -> QueryEntities<'_, F, C> {
        QueryEntities {
            completeness: self.completeness,
            entity_type: self.selection.entity_type.as_ref(),
            ids: &self.ids,
            id_pattern: self.id_pattern.as_ref(),
            selectors: &self.selectors,
            attrs: &self.attrs,
            q: self.selection.q.as_ref(),
            geo_q: self.selection.geo_q.as_ref(),
            scope_q: self.selection.scope_q.as_ref(),
            csf: self.selection.csf.as_ref(),
            pick: self.selection.pick.as_ref(),
            omit: self.selection.omit.as_ref(),
            expand_values: &self.expand_values,
            json_keys: &self.json_keys,
            dataset_ids: &self.dataset_ids,
            lang: self.selection.lang.as_ref(),
            join: self.join,
            join_level: self.join_level,
            contained_by: &self.contained_by,
            ordering: self.ordering.as_ref(),
            split_entities: self.split_entities,
            entity_map: self.entity_map,
            system_attributes: self.system_attributes,
            limit: self.limit,
            offset: self.offset,
            count: self.count,
            locality: self.locality,
            method: self.method,
            spelling: self.spelling,
            format: self.format,
        }
    }
}

impl<I, F, C> PagedQuery<I> for BuiltEntityQuery<'_, F, C>
where
    F: Copy + Debug + Send + Sync,
    C: Copy + Debug + Send + Sync,
    for<'q> QueryEntities<'q, F, C>: SnapshotOperation<Outcome = Page<I>>,
{
    fn operation(&self) -> impl SnapshotOperation<Outcome = Page<I>> + Send + Sync {
        self.query_entities()
    }

    fn operation_at(&self, offset: u32) -> Box<dyn SnapshotOperation<Outcome = Page<I>> + Send + Sync + '_> {
        Box::new(QueryEntities {
            offset: Some(offset),
            ..self.query_entities()
        })
    }

    fn limit(&self) -> Option<u32> {
        self.limit
    }

    fn join(&self) -> Option<Join> {
        self.join
    }
}
