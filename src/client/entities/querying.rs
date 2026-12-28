//! Query Entities (clauses 6.4.3.2 and 6.23.3.1), one method per representation family and per completeness.

use crate::{
    client::{
        Answering,
        ClientError,
        Entities,
        Transport,
        arguments::{SelectionBuilders, built, names, positive_join_level, selectors_built},
        entities::built_query::BuiltEntityQuery,
        query_call::QueryCall,
    },
    http::{
        QueryParameter,
        operation::{EntityMapRequest, GeoJson, QueryMethod, RepresentationSpelling, ResultsCount, Simplified, SystemAttributes},
    },
    model::{AttributeName, AttributeNameDraft, Complete, DatasetId, Entity, EntityId, Feature, Lossless, Output, Projected, SimplifiedEntity, Tenant},
    query::{
        EntitySelectorDraft,
        EntitySplitting,
        IdPattern,
        Join,
        Locality,
        builders::SelectorTypeBuilder,
        geoquery::builders::GeoQueryBuilder,
        language_filter::builders::LanguageFilterBuilder,
        ordering::builders::EntityOrderingBuilder,
        projection::builders::ProjectionBuilder,
        q::builders::QueryBuilder,
        scope_query::builders::ScopeQueryBuilder,
    },
};
use bon::bon;

/// Generates the Query Entities method for one representation and one completeness.
///
/// `$name => $builder, $state` names the method's builder and the module of its state. The format is given as its value,
/// its type, the lifetime of its parameters if it borrows any, and those parameters.
macro_rules! query_method {
    (
        $(#[doc = $doc:literal])*
        $name:ident => $builder:ident, $state:ident,
        $format:ident => $format_value:expr, $format_type:ty, [$($format_lifetime:lifetime)?], [$($format_parameter:tt)*],
        completeness => $completeness:ident
    ) => {
        #[bon]
        impl<'c, T: Transport, M: Answering> Entities<'c, T, M> {
            $(#[doc = $doc])*
            #[builder(
                builder_type(name = $builder, doc {
                    /// The arguments of a query of entities, set in any order.
                    ///
                    /// `send()` asks for one page. `overlapping_pages()`, which a query of projected entities does not have,
                    /// walks over every entity.
                }),
                state_mod = $state,
                derive(Debug),
                finish_fn(name = finish, vis = "")
            )]
            pub fn $name<'s, 'm, $($format_lifetime,)? 't>(
                &'s self,
                #[builder(into)] entity_type: Option<SelectorTypeBuilder>,
                #[builder(default, with = |ids: impl IntoIterator<Item = EntityId>| ids.into_iter().collect())] ids: Vec<EntityId>,
                #[builder(into)] id_pattern: Option<IdPattern>,
                #[builder(default, with = |selectors: impl IntoIterator<Item = impl Into<EntitySelectorDraft>>| selectors.into_iter().map(Into::into).collect())]
                selectors: Vec<EntitySelectorDraft>,
                #[builder(into)] q: Option<QueryBuilder>,
                #[builder(into)] geo_q: Option<GeoQueryBuilder>,
                #[builder(into)] scope_q: Option<ScopeQueryBuilder>,
                #[builder(into)] csf: Option<QueryBuilder>,
                #[builder(default, with = |names: impl IntoIterator<Item = impl Into<AttributeNameDraft>>| names.into_iter().map(Into::into).collect())] attrs: Vec<AttributeNameDraft>,
                #[builder(into)] pick: Option<ProjectionBuilder>,
                #[builder(into)] omit: Option<ProjectionBuilder>,
                #[builder(default, with = |names: impl IntoIterator<Item = impl Into<AttributeNameDraft>>| names.into_iter().map(Into::into).collect())] expand_values: Vec<AttributeNameDraft>,
                #[builder(default, with = |names: impl IntoIterator<Item = impl Into<AttributeNameDraft>>| names.into_iter().map(Into::into).collect())] json_keys: Vec<AttributeNameDraft>,
                #[builder(default, with = |ids: impl IntoIterator<Item = DatasetId>| ids.into_iter().collect())] dataset_ids: Vec<DatasetId>,
                #[builder(into)] lang: Option<LanguageFilterBuilder>,
                join: Option<Join>,
                join_level: Option<u32>,
                #[builder(default, with = |ids: impl IntoIterator<Item = EntityId>| ids.into_iter().collect())] contained_by: Vec<EntityId>,
                #[builder(into)] ordering: Option<EntityOrderingBuilder>,
                #[builder(default)] split_entities: EntitySplitting,
                entity_map: Option<&'m EntityMapRequest>,
                #[builder(default)] system_attributes: SystemAttributes,
                limit: Option<u32>,
                offset: Option<u32>,
                #[builder(default)] count: ResultsCount,
                #[builder(default)] locality: Locality,
                #[builder(default)] method: QueryMethod,
                #[builder(default)] spelling: RepresentationSpelling,
                $($format_parameter)*
                tenant: Option<&'t Tenant>,
            ) -> Result<QueryCall<'c, 't, T, M, BuiltEntityQuery<'m, $format_type, $completeness>>, ClientError<T::Error>> {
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
                let $format = $format_value;
                let query = BuiltEntityQuery {
                    selection,
                    ids,
                    id_pattern,
                    selectors: selectors_built(selectors)?,
                    attrs: names(QueryParameter::Attrs, attrs)?,
                    expand_values: names(QueryParameter::ExpandValues, expand_values)?,
                    json_keys: names(QueryParameter::JsonKeys, json_keys)?,
                    dataset_ids,
                    join,
                    join_level: positive_join_level(join_level)?,
                    contained_by,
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
    /// Query Entities (clauses 6.4.3.2 and 6.23.3.1), in normalized or concise representation.
    ///
    /// At least an entity type (every type, `*`, makes the query local), attributes, a `q` or a geoquery is needed
    /// unless the query is local (clause 6.4.3.2), more than one entity selection needs the POST binding (Tables
    /// 6.4.3.2-1 and 5.2.23-1), `limit` 0 needs `count` (clause 6.3.13), and a `pick` or `omit` must keep `id` and
    /// `type` ([`query_projected`] reads an answer without them); `send()` refuses the request otherwise.
    ///
    /// [`query_projected`]: Entities::query_projected
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request is refused before sending, an argument is invalid, or the call
    /// fails.
    query => EntitiesQueryBuilder, entities_query_builder,
    format => form, Lossless, [], [#[builder(default)] form: Lossless,],
    completeness => Complete
);

query_method!(
    /// Query Entities (clauses 6.4.3.2 and 6.23.3.1), in simplified representation (clause 4.5.4).
    ///
    /// At least an entity type (every type, `*`, makes the query local), attributes, a `q` or a geoquery is needed
    /// unless the query is local (clause 6.4.3.2), more than one entity selection needs the POST binding (Tables
    /// 6.4.3.2-1 and 5.2.23-1), `limit` 0 needs `count` (clause 6.3.13), and a `pick` or `omit` must keep `id` and
    /// `type` ([`query_projected_simplified`] reads an answer without them); `send()` refuses the request otherwise.
    ///
    /// [`query_projected_simplified`]: Entities::query_projected_simplified
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request is refused before sending, an argument is invalid, or the call
    /// fails.
    query_simplified => EntitiesQuerySimplifiedBuilder, entities_query_simplified_builder,
    format => Simplified, Simplified, [], [],
    completeness => Complete
);

query_method!(
    /// Query Entities (clauses 6.4.3.2 and 6.23.3.1) with a `pick` or `omit` that may remove `id` or `type`
    /// (clause 4.21), in normalized or concise representation.
    ///
    /// At least an entity type (every type, `*`, makes the query local), attributes, a `q` or a geoquery is needed
    /// unless the query is local (clause 6.4.3.2), more than one entity selection needs the POST binding (Tables
    /// 6.4.3.2-1 and 5.2.23-1), and `limit` 0 needs `count` (clause 6.3.13). The projection also applies to linked
    /// entities (clause 4.21), which are read as projected entities.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request is refused before sending, an argument is invalid, or the call
    /// fails.
    query_projected => EntitiesQueryProjectedBuilder, entities_query_projected_builder,
    format => form, Lossless, [], [#[builder(default)] form: Lossless,],
    completeness => Projected
);

query_method!(
    /// Query Entities (clauses 6.4.3.2 and 6.23.3.1) with a `pick` or `omit` that may remove `id` or `type`
    /// (clause 4.21), in simplified representation (clause 4.5.4).
    ///
    /// At least an entity type (every type, `*`, makes the query local), attributes, a `q` or a geoquery is needed
    /// unless the query is local (clause 6.4.3.2), more than one entity selection needs the POST binding (Tables
    /// 6.4.3.2-1 and 5.2.23-1), and `limit` 0 needs `count` (clause 6.3.13). The projection also applies to linked
    /// entities (clause 4.21), which are read as projected entities.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request is refused before sending, an argument is invalid, or the call
    /// fails.
    query_projected_simplified => EntitiesQueryProjectedSimplifiedBuilder, entities_query_projected_simplified_builder,
    format => Simplified, Simplified, [], [],
    completeness => Projected
);

query_method!(
    /// Query Entities (clauses 6.4.3.2 and 6.23.3.1) in `GeoJSON` representation (`Accept: application/geo+json`,
    /// clauses 4.5.16.3 and 6.3.15), the attributes in normalized or concise representation: pages of Features
    /// whose geometry is the value of `geometry_property`, or of `location` when it is not set.
    ///
    /// At least an entity type (every type, `*`, makes the query local), attributes, a `q` or a geoquery is needed
    /// unless the query is local (clause 6.4.3.2), more than one entity selection needs the POST binding (Tables
    /// 6.4.3.2-1 and 5.2.23-1), and `limit` 0 needs `count` (clause 6.3.13); `send()` refuses the request otherwise.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request is refused before sending, an argument is invalid, or the call
    /// fails.
    query_geo_json => EntitiesQueryGeoJsonBuilder, entities_query_geo_json_builder,
    format => GeoJson { form, geometry_property }, GeoJson<'g, Lossless>, ['g], [#[builder(default)] form: Lossless, geometry_property: Option<&'g AttributeName>,],
    completeness => Complete
);

query_method!(
    /// Query Entities (clauses 6.4.3.2 and 6.23.3.1) in simplified `GeoJSON` representation (`Accept:
    /// application/geo+json`, clauses 4.5.17.2 and 6.3.15): pages of Features whose geometry is the value of
    /// `geometry_property`, or of `location` when it is not set.
    ///
    /// At least an entity type (every type, `*`, makes the query local), attributes, a `q` or a geoquery is needed
    /// unless the query is local (clause 6.4.3.2), more than one entity selection needs the POST binding (Tables
    /// 6.4.3.2-1 and 5.2.23-1), and `limit` 0 needs `count` (clause 6.3.13); `send()` refuses the request otherwise.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request is refused before sending, an argument is invalid, or the call
    /// fails.
    query_geo_json_simplified => EntitiesQueryGeoJsonSimplifiedBuilder, entities_query_geo_json_simplified_builder,
    format => GeoJson { form: Simplified, geometry_property }, GeoJson<'g, Simplified>, ['g], [geometry_property: Option<&'g AttributeName>,],
    completeness => Complete
);

send_query!(EntitiesQueryBuilder<'_, '_, '_, '_>, entities_query_builder, Entity<Output>);
send_query!(
    EntitiesQuerySimplifiedBuilder<'_, '_, '_, '_>,
    entities_query_simplified_builder,
    SimplifiedEntity
);
send_query!(EntitiesQueryProjectedBuilder<'_, '_, '_, '_>, entities_query_projected_builder, Entity<Output, Projected>);
send_query!(
    EntitiesQueryProjectedSimplifiedBuilder<'_, '_, '_, '_>,
    entities_query_projected_simplified_builder,
    SimplifiedEntity<Projected>
);
send_query!(
    EntitiesQueryGeoJsonBuilder<'_, '_, '_, '_, '_>,
    entities_query_geo_json_builder,
    Feature<Entity<Output>>
);
send_query!(
    EntitiesQueryGeoJsonSimplifiedBuilder<'_, '_, '_, '_, '_>,
    entities_query_geo_json_simplified_builder,
    Feature<SimplifiedEntity>
);

overlapping_pages!(EntitiesQueryBuilder<'c, '_, 'c, 'c>, entities_query_builder, Entity<Output> => |entity| &entity.id);
overlapping_pages!(EntitiesQuerySimplifiedBuilder<'c, '_, 'c, 'c>, entities_query_simplified_builder, SimplifiedEntity => |entity| &entity.id);
overlapping_pages!(EntitiesQueryGeoJsonBuilder<'c, '_, 'c, 'c, 'c>, entities_query_geo_json_builder, Feature<Entity<Output>> => |feature| &feature.entity.id);
overlapping_pages!(EntitiesQueryGeoJsonSimplifiedBuilder<'c, '_, 'c, 'c, 'c>, entities_query_geo_json_simplified_builder, Feature<SimplifiedEntity> => |feature| &feature.entity.id);
