//! Query Temporal Evolution of Entities (clauses 6.18.3.2 and 6.24.3.1), once per representation and once per
//! completeness.

use crate::{
    client::{
        Answering,
        ClientError,
        Temporal,
        Transport,
        arguments::{SelectionBuilders, build, built, names, selectors_built},
        temporal::instance_paging,
    },
    http::{
        Page,
        QueryParameter,
        operation::{
            Aggregated,
            EntityMapRequest,
            NormalizedTemporal,
            QueryMethod,
            QueryTemporalEvolution,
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
        ordering::{EntityOrdering, builders::EntityOrderingBuilder},
        projection::builders::ProjectionBuilder,
        q::builders::QueryBuilder,
        scope_query::builders::ScopeQueryBuilder,
        temporal_query::{TemporalQuery, builders},
    },
};
use bon::bon;

/// Generates the Query Temporal Evolution method for one representation and one completeness.
///
/// `$name => $builder` names the method's builder where bon's default, `Temporal` and the method name, would
/// collide with a builder of another namespace.
macro_rules! query_method {
    (
        $(#[doc = $doc:literal])*
        $name:ident $(=> $builder:ident)?, $item:ty,
        $format:ident => $format_value:expr, [$($format_parameter:tt)*],
        completeness => $completeness:expr
    ) => {
        #[bon]
        impl<T: Transport, M: Answering> Temporal<'_, T, M> {
            $(#[doc = $doc])*
            #[builder($(builder_type = $builder,)? derive(Debug), finish_fn(name = send, doc {
                /// Sends the request and reads the response.
                ///
                /// # Errors
                ///
                /// Returns [`ClientError`] when an argument is invalid, the request is refused before sending, the
                /// broker answers with an error, or the transport fails.
            }))]
            pub async fn $name(
                &self,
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
                entity_map: Option<&EntityMapRequest>,
                #[builder(default)] system_attributes: SystemAttributes,
                first_n: Option<u64>,
                offset_n: Option<u64>,
                limit: Option<u32>,
                offset: Option<u32>,
                #[builder(default)] count: ResultsCount,
                #[builder(default)] locality: Locality,
                #[builder(default)] method: QueryMethod,
                $($format_parameter)*
                #[builder(default)] spelling: RepresentationSpelling,
                tenant: Option<&Tenant>,
            ) -> Result<M::Answer<Page<$item>>, ClientError<T::Error>> {
                let temporal_q: TemporalQuery = build(temporal_q)?;
                let selection = SelectionBuilders {
                    entity_type,
                    q,
                    geo_q,
                    scope_q,
                    csf,
                    pick,
                    omit,
                    lang,
                }
                .build()?;
                let attrs = names(QueryParameter::Attrs, attrs)?;
                let expand_values = names(QueryParameter::ExpandValues, expand_values)?;
                let json_keys = names(QueryParameter::JsonKeys, json_keys)?;
                let ordering: Option<EntityOrdering> = built(ordering)?;
                let selectors = selectors_built(selectors)?;
                let $format = $format_value;
                let query = QueryTemporalEvolution {
                    entity_type: selection.entity_type.as_ref(),
                    ids: &ids,
                    id_pattern: id_pattern.as_ref(),
                    selectors: &selectors,
                    attrs: &attrs,
                    q: selection.q.as_ref(),
                    geo_q: selection.geo_q.as_ref(),
                    scope_q: selection.scope_q.as_ref(),
                    csf: selection.csf.as_ref(),
                    pick: selection.pick.as_ref(),
                    omit: selection.omit.as_ref(),
                    expand_values: &expand_values,
                    json_keys: &json_keys,
                    dataset_ids: &dataset_ids,
                    lang: selection.lang.as_ref(),
                    temporal_q: &temporal_q,
                    instance_paging: instance_paging(first_n, offset_n)?,
                    ordering: ordering.as_ref(),
                    split_entities,
                    entity_map,
                    system_attributes,
                    limit,
                    offset,
                    count,
                    locality,
                    method,
                    format: $format,
                    spelling,
                    completeness: $completeness,
                };
                self.route.send_selection(&query, tenant).await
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
    query => QueryTemporalBuilder, TemporalEntity<Output>,
    format => NormalizedTemporal, [],
    completeness => Complete
);

query_method!(
    /// Query Temporal Evolution of Entities (clauses 6.18.3.2 and 6.24.3.1), in simplified temporal
    /// representation (`format=temporalValues`, clause 4.5.9).
    ///
    /// The same checks as [`query`](Temporal::query) apply.
    query_values, SimplifiedTemporalEntity,
    format => SimplifiedTemporal, [],
    completeness => Complete
);

query_method!(
    /// Query Temporal Evolution of Entities (clauses 6.18.3.2 and 6.24.3.1), in aggregated temporal
    /// representation (`format=aggregatedValues`, clause 4.5.19).
    ///
    /// The same checks as [`query`](Temporal::query) apply, and the temporal query must name the aggregation methods,
    /// or `send()` reports
    /// [`ArgumentError::AggregationWithoutMethods`](crate::http::operation::ArgumentError::AggregationWithoutMethods).
    query_aggregated, AggregatedTemporalEntity,
    format => Aggregated, [],
    completeness => Complete
);

query_method!(
    /// Query Temporal Evolution of Entities (clauses 6.18.3.2 and 6.24.3.1) with a `pick` or `omit` that may
    /// remove `id` or `type` (clause 4.21), in normalized representation.
    query_projected, TemporalEntity<Output, Projected>,
    format => NormalizedTemporal, [],
    completeness => Projected
);

query_method!(
    /// Query Temporal Evolution of Entities (clauses 6.18.3.2 and 6.24.3.1) with a `pick` or `omit` that may
    /// remove `id` or `type` (clause 4.21), in simplified temporal representation.
    query_projected_values, SimplifiedTemporalEntity<Projected>,
    format => SimplifiedTemporal, [],
    completeness => Projected
);

query_method!(
    /// Query Temporal Evolution of Entities (clauses 6.18.3.2 and 6.24.3.1) with a `pick` or `omit` that may
    /// remove `id` or `type` (clause 4.21), in aggregated temporal representation.
    query_projected_aggregated, AggregatedTemporalEntity<Projected>,
    format => Aggregated, [],
    completeness => Projected
);
