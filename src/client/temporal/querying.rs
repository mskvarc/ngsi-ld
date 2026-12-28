//! Query Temporal Evolution of Entities (clauses 6.18.3.2 and 6.24.3.1), once per representation and once per
//! completeness.

use crate::{
    client::{
        Answering,
        ClientError,
        Temporal,
        Transport,
        arguments::{SelectionBuilders, build, built, names, selectors_built},
        query_call::QueryCall,
        temporal::{built_query::BuiltTemporalQuery, instance_paging},
    },
    http::{
        QueryParameter,
        operation::{
            Aggregated,
            EntityMapRequest,
            NormalizedTemporal,
            QueryMethod,
            RepresentationSpelling,
            ResultsCount,
            SimplifiedTemporal,
            SystemAttributes,
        },
    },
    model::{
        AttributeNameDraft,
        Complete,
        DatasetId,
        EntityId,
        Output,
        Projected,
        Tenant,
        evolution::{AggregatedTemporalEntity, SimplifiedTemporalEntity, TemporalAttributeNameDraft, TemporalEntity},
    },
    query::{
        EntitySelectorDraft,
        EntitySplitting,
        IdPattern,
        Locality,
        builders::SelectorTypeBuilder,
        geoquery::builders::GeoQueryBuilder,
        language_filter::builders::LanguageFilterBuilder,
        ordering::builders::EntityOrderingBuilder,
        projection::builders::ProjectionBuilder,
        q::builders::QueryBuilder,
        scope_query::builders::ScopeQueryBuilder,
        temporal_query::builders,
    },
};
use bon::bon;

/// Generates the Query Temporal Evolution method for one representation and one completeness.
///
/// `$name => $builder, $state` names the method's builder and the module of its state.
macro_rules! query_method {
    (
        $(#[doc = $doc:literal])*
        $name:ident => $builder:ident, $state:ident,
        format => $format:ident, completeness => $completeness:ident
    ) => {
        #[bon]
        impl<'c, T: Transport, M: Answering> Temporal<'c, T, M> {
            $(#[doc = $doc])*
            #[builder(
                builder_type(name = $builder, doc {
                    /// The arguments of a query of the temporal evolution of entities, set in any order.
                    ///
                    /// `send()` asks for one page. `overlapping_pages()`, which a query of projected entities does not have,
                    /// walks over every entity.
                }),
                state_mod = $state,
                derive(Debug),
                finish_fn(name = finish, vis = "")
            )]
            pub fn $name<'s, 'm, 't>(
                &'s self,
                #[builder(start_fn, into)] temporal_q: builders::TemporalQueryBuilder,
                #[builder(into)] entity_type: Option<SelectorTypeBuilder>,
                #[builder(default, with = |ids: impl IntoIterator<Item = EntityId>| ids.into_iter().collect())] ids: Vec<EntityId>,
                #[builder(into)] id_pattern: Option<IdPattern>,
                #[builder(default, with = |selectors: impl IntoIterator<Item = impl Into<EntitySelectorDraft>>| selectors.into_iter().map(Into::into).collect())]
                selectors: Vec<EntitySelectorDraft>,
                #[builder(into)] q: Option<QueryBuilder>,
                #[builder(into)] geo_q: Option<GeoQueryBuilder>,
                #[builder(into)] scope_q: Option<ScopeQueryBuilder>,
                #[builder(into)] csf: Option<QueryBuilder>,
                #[builder(default, with = |names: impl IntoIterator<Item = impl Into<TemporalAttributeNameDraft>>| names.into_iter().map(Into::into).collect())] attrs: Vec<TemporalAttributeNameDraft>,
                #[builder(into)] pick: Option<ProjectionBuilder>,
                #[builder(into)] omit: Option<ProjectionBuilder>,
                #[builder(default, with = |names: impl IntoIterator<Item = impl Into<AttributeNameDraft>>| names.into_iter().map(Into::into).collect())] expand_values: Vec<AttributeNameDraft>,
                #[builder(default, with = |names: impl IntoIterator<Item = impl Into<AttributeNameDraft>>| names.into_iter().map(Into::into).collect())] json_keys: Vec<AttributeNameDraft>,
                #[builder(default, with = |ids: impl IntoIterator<Item = DatasetId>| ids.into_iter().collect())] dataset_ids: Vec<DatasetId>,
                #[builder(into)] lang: Option<LanguageFilterBuilder>,
                #[builder(into)] ordering: Option<EntityOrderingBuilder>,
                #[builder(default)] split_entities: EntitySplitting,
                entity_map: Option<&'m EntityMapRequest>,
                #[builder(default)] system_attributes: SystemAttributes,
                first_n: Option<u64>,
                offset_n: Option<u64>,
                limit: Option<u32>,
                offset: Option<u32>,
                #[builder(default)] count: ResultsCount,
                #[builder(default)] locality: Locality,
                #[builder(default)] method: QueryMethod,
                #[builder(default)] spelling: RepresentationSpelling,
                tenant: Option<&'t Tenant>,
            ) -> Result<QueryCall<'c, 't, T, M, BuiltTemporalQuery<'m, $format, $completeness>>, ClientError<T::Error>> {
                let query = BuiltTemporalQuery {
                    temporal_q: build(temporal_q)?,
                    instance_paging: instance_paging(first_n, offset_n)?,
                    selection: SelectionBuilders {
                        entity_type,
                        q,
                        geo_q,
                        scope_q,
                        csf,
                        pick,
                        omit,
                        lang,
                    }
                    .build()?,
                    ids,
                    id_pattern,
                    selectors: selectors_built(selectors)?,
                    attrs: names(QueryParameter::Attrs, attrs)?,
                    expand_values: names(QueryParameter::ExpandValues, expand_values)?,
                    json_keys: names(QueryParameter::JsonKeys, json_keys)?,
                    dataset_ids,
                    ordering: built(ordering)?,
                    split_entities,
                    entity_map,
                    system_attributes,
                    limit,
                    offset,
                    count,
                    locality,
                    method,
                    spelling,
                    format: $format,
                    completeness: $completeness,
                };
                Ok(QueryCall { route: self.route.again(), tenant, query })
            }
        }
    };
}

query_method!(
    /// Query Temporal Evolution of Entities (clauses 6.18.3.2 and 6.24.3.1), in normalized
    /// representation; the first page, which [`Client::pages`](crate::client::Client::pages) walks on.
    ///
    /// At least an entity type, attributes, a `q` or a geoquery is needed unless the query is local, `limit` 0 needs
    /// `count` (clause 6.3.13), the ordering may only order by `id` (Table 6.18.3.2-1), a `pick` or `omit` must
    /// keep `id` and `type` ([`query_projected`] reads an answer without them), and `first_n`, which pages the
    /// instances with `offset_n` (ETSI TS 104 176 clause 6.4.7.3), must be positive and stand without a `lastN` in
    /// the temporal query; `send()` refuses the request otherwise.
    ///
    /// [`query_projected`]: Temporal::query_projected
    query => QueryTemporalBuilder, query_temporal_builder,
    format => NormalizedTemporal, completeness => Complete
);

query_method!(
    /// Query Temporal Evolution of Entities (clauses 6.18.3.2 and 6.24.3.1), in simplified temporal
    /// representation (`format=temporalValues`, clause 4.5.9).
    ///
    /// The same checks as [`query`](Temporal::query) apply.
    query_values => TemporalQueryValuesBuilder, temporal_query_values_builder,
    format => SimplifiedTemporal, completeness => Complete
);

query_method!(
    /// Query Temporal Evolution of Entities (clauses 6.18.3.2 and 6.24.3.1), in aggregated temporal
    /// representation (`format=aggregatedValues`, clause 4.5.19).
    ///
    /// The same checks as [`query`](Temporal::query) apply, and the temporal query must name the aggregation methods,
    /// or `send()` reports
    /// [`ArgumentError::AggregationWithoutMethods`](crate::http::operation::ArgumentError::AggregationWithoutMethods).
    query_aggregated => TemporalQueryAggregatedBuilder, temporal_query_aggregated_builder,
    format => Aggregated, completeness => Complete
);

query_method!(
    /// Query Temporal Evolution of Entities (clauses 6.18.3.2 and 6.24.3.1) with a `pick` or `omit` that may
    /// remove `id` or `type` (clause 4.21), in normalized representation.
    query_projected => TemporalQueryProjectedBuilder, temporal_query_projected_builder,
    format => NormalizedTemporal, completeness => Projected
);

query_method!(
    /// Query Temporal Evolution of Entities (clauses 6.18.3.2 and 6.24.3.1) with a `pick` or `omit` that may
    /// remove `id` or `type` (clause 4.21), in simplified temporal representation.
    query_projected_values => TemporalQueryProjectedValuesBuilder, temporal_query_projected_values_builder,
    format => SimplifiedTemporal, completeness => Projected
);

query_method!(
    /// Query Temporal Evolution of Entities (clauses 6.18.3.2 and 6.24.3.1) with a `pick` or `omit` that may
    /// remove `id` or `type` (clause 4.21), in aggregated temporal representation.
    query_projected_aggregated => TemporalQueryProjectedAggregatedBuilder, temporal_query_projected_aggregated_builder,
    format => Aggregated, completeness => Projected
);

send_query!(QueryTemporalBuilder<'_, '_, '_, '_>, query_temporal_builder, TemporalEntity<Output>);
send_query!(
    TemporalQueryValuesBuilder<'_, '_, '_, '_>,
    temporal_query_values_builder,
    SimplifiedTemporalEntity
);
send_query!(
    TemporalQueryAggregatedBuilder<'_, '_, '_, '_>,
    temporal_query_aggregated_builder,
    AggregatedTemporalEntity
);
send_query!(TemporalQueryProjectedBuilder<'_, '_, '_, '_>, temporal_query_projected_builder, TemporalEntity<Output, Projected>);
send_query!(
    TemporalQueryProjectedValuesBuilder<'_, '_, '_, '_>,
    temporal_query_projected_values_builder,
    SimplifiedTemporalEntity<Projected>
);
send_query!(
    TemporalQueryProjectedAggregatedBuilder<'_, '_, '_, '_>,
    temporal_query_projected_aggregated_builder,
    AggregatedTemporalEntity<Projected>
);

overlapping_pages!(QueryTemporalBuilder<'c, '_, 'c, 'c>, query_temporal_builder, TemporalEntity<Output> => |entity| &entity.id);
overlapping_pages!(TemporalQueryValuesBuilder<'c, '_, 'c, 'c>, temporal_query_values_builder, SimplifiedTemporalEntity => |entity| &entity.id);
overlapping_pages!(TemporalQueryAggregatedBuilder<'c, '_, 'c, 'c>, temporal_query_aggregated_builder, AggregatedTemporalEntity => |entity| &entity.id);
