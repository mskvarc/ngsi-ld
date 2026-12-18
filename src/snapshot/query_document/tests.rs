//! The queries a snapshot holds.

use crate::{
    model::{
        AttributeName,
        BuildError,
        DocumentError,
        EntityId,
        MemberError,
        MemberProblem,
        evolution::{AggregationMethod, TemporalAttributeName},
        reader::parse_json,
    },
    query::{
        EntityMapReturn,
        EntitySelector,
        EntitySplitting,
        Join,
        Problem as QueryProblem,
        language_filter,
        ordering,
        projection,
        q,
        temporal_query::{self, TemporalQuery},
    },
    snapshot::{EntityQuery, Problem, QueryDocument, QueryKind, QueryMember, SnapshotField, TemporalEvolutionQuery, query_document::reader::read_query},
    subscription::ReadErrorKind,
};
use iri_rs::iri;
use pretty_assertions::assert_eq;
use std::num::NonZeroU32;

/// Reads a query of kind `K`.
fn read<K: QueryKind>(text: &str) -> Result<QueryDocument<K>, DocumentError<ReadErrorKind<Problem>>> {
    read_query(parse_json(text)?)
}

/// An entity query holding every member of Table 5.2.23-1, in canonical order.
const EVERY_MEMBER: &str = concat!(
    r#"{"type":"Query","entities":[{"type":"Vehicle"},{"type":"Car","id":"urn:ngsi-ld:Vehicle:A4567"}],"q":"speed>50","#,
    r#""geoQ":{"georel":"near;maxDistance==2000","geometry":"Point","coordinates":[8,40]},"scopeQ":"/Madrid","attrs":["speed"],"#,
    r#""pick":["speed","brandName"],"omit":["scope"],"csf":"brandName==\"Mercedes\"","containedBy":["urn:ngsi-ld:Building:1"],"#,
    r#""datasetId":["@none","urn:ngsi-ld:dataset:gps"],"expandValues":"gender","entityMap":true,"entityMapLifetime":"PT1H","#,
    r#""jsonKeys":"parkingTickets","join":"inline","joinLevel":2,"lang":"fr-CH,fr;q=0.9","#,
    r#""ordering":{"orderBy":["name","location;dist-asc"],"collation":"und-u-ks-identic","geometry":"LineString","coordinates":[[13.3986,52.5547],[13.4,52.6]]},"#,
    r#""splitEntities":false}"#
);

#[test]
fn an_entity_query_with_every_member_round_trips_typed() {
    let query = read::<EntityQuery>(EVERY_MEMBER).unwrap();
    assert_eq!(query.render().to_string(), EVERY_MEMBER);
    assert_eq!(query.entities().len(), 2);
    assert_eq!(query.join(), Some(Join::Inline));
    assert_eq!(query.join_level().map(NonZeroU32::get), Some(2));
    assert_eq!(query.entity_map(), EntityMapReturn::Returned);
    assert_eq!(query.split_entities(), EntitySplitting::Whole);
    assert_eq!(query.dataset_ids().map(<[_]>::len), Some(2));
    assert!(query.ordering().is_some_and(|ordering| ordering.origin().is_some()));
}

#[test]
fn a_temporal_query_carries_its_aggregation() {
    let text = r#"{"type":"Query","entities":[{"type":"Vehicle"}],"temporalQ":{"timerel":"before","timeAt":"2030-01-01T00:00:00Z"},"aggrParams":{"aggrMethods":"min,max","aggrPeriodDuration":"PT1H"}}"#;
    let query = read::<TemporalEvolutionQuery>(text).unwrap();
    assert_eq!(query.render().to_string(), text);
    assert_eq!(
        query.temporal_q().render().to_string(),
        r#"{"timerel":"before","timeAt":"2030-01-01T00:00:00Z"}"#
    );
    assert_eq!(
        query.aggr_params().map(|params| params.methods().as_slice().to_vec()),
        Some(vec![AggregationMethod::Min, AggregationMethod::Max])
    );
    let error = read::<TemporalEvolutionQuery>(&text.replace(r#"{"aggrMethods":"min,max","aggrPeriodDuration":"PT1H"}"#, "{}")).unwrap_err();
    assert!(
        matches!(error.kind, ReadErrorKind::Member(MemberError::MissingMember { member: "aggrMethods" })),
        "{error:?}"
    );
    assert_eq!(error.path.to_string(), "aggrParams");
}

#[test]
fn a_temporal_query_orders_by_id_under_a_collation_and_needs_order_by_to_be_an_array() {
    let text = concat!(
        r#"{"type":"Query","entities":[{"type":"Vehicle"}],"temporalQ":{"timerel":"after","timeAt":"2020-01-01T00:00:00Z"},"#,
        r#""ordering":{"orderBy":["id;desc"],"collation":"und-u-kn-true"}}"#
    );
    let query = read::<TemporalEvolutionQuery>(text).unwrap();
    assert_eq!(query.render().to_string(), text);
    assert_eq!(
        query.ordering().and_then(|ordering| ordering.collation()).map(ToString::to_string).as_deref(),
        Some("und-u-kn-true")
    );
    let bare = read::<TemporalEvolutionQuery>(&text.replace(r#"["id;desc"]"#, r#""id;desc""#)).unwrap_err();
    assert_eq!(bare.path.to_string(), "ordering.orderBy");
}

#[test]
fn a_query_builder_refuses_only_what_the_tables_forbid() {
    let problems = |build: Result<QueryDocument<EntityQuery>, BuildError<Problem>>| build.unwrap_err().problems().to_vec();
    let levelled = QueryDocument::<EntityQuery>::builder().join_level(2).build().unwrap();
    assert_eq!(levelled.join_level(), NonZeroU32::new(2));
    let empty = read::<EntityQuery>(r#"{"type":"Query","containedBy":[]}"#).unwrap_err();
    assert_eq!(empty.path.to_string(), "containedBy");
    let contained = QueryDocument::<EntityQuery>::builder()
        .contained_by([EntityId::from(iri!("urn:ngsi-ld:Vehicle:A4567"))])
        .build()
        .unwrap();
    assert_eq!(contained.contained_by().len(), 1);
    let forwarded = read::<EntityQuery>(r#"{"type":"Query","containedBy":["urn:ngsi-ld:Vehicle:A4567"]}"#).unwrap();
    assert_eq!(forwarded, contained);
    assert_eq!(
        problems(QueryDocument::builder().entities(Vec::<EntitySelector>::new()).build()),
        [Problem::Member(MemberProblem::Empty {
            member: SnapshotField::Query(QueryMember::Entities)
        })]
    );
    let temporal = QueryDocument::temporal_builder(TemporalQuery::after("2030-01-01T00:00:00Z".parse().unwrap()))
        .join(Join::Flat)
        .join_level(1)
        .build()
        .unwrap();
    assert_eq!(temporal.join(), Some(Join::Flat));
}

#[test]
fn every_invalid_query_language_builder_is_named_by_its_member() {
    let error = QueryDocument::<EntityQuery>::builder()
        .q(q::attr("speed limit").gt(50))
        .pick(projection::attributes(["a b"]))
        .lang(language_filter::language("not a tag"))
        .ordering(ordering::nearest("location"))
        .build()
        .unwrap_err();
    let members: Vec<_> = error
        .problems()
        .iter()
        .map(|problem| {
            if let Problem::Member(MemberProblem::InvalidQuery { member, .. }) = problem {
                Some(*member)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        members,
        [QueryMember::Q, QueryMember::Pick, QueryMember::Lang, QueryMember::Ordering].map(|member| Some(SnapshotField::Query(member)))
    );
    let history = QueryDocument::temporal_builder(temporal_query::after("2024-05-01T10:00:00Z".parse().unwrap()).last_n(0))
        .build()
        .unwrap_err();
    assert!(
        matches!(
            history.problems(),
            [Problem::Member(MemberProblem::InvalidQuery {
                member: SnapshotField::Query(QueryMember::TemporalQ),
                source,
            })] if matches!(source.problems(), [QueryProblem::ZeroLastN])
        ),
        "{history:?}"
    );
}

#[test]
fn an_invalid_attribute_name_and_a_join_level_of_zero_are_named_by_their_member() {
    let error = QueryDocument::<EntityQuery>::builder().attrs(["1x"]).join_level(0).build().unwrap_err();
    assert!(
        matches!(
            error.problems(),
            [
                Problem::Member(MemberProblem::NotPositive {
                    member: SnapshotField::Query(QueryMember::JoinLevel),
                    ..
                }),
                Problem::Member(MemberProblem::InvalidAttributeName {
                    member: SnapshotField::Query(QueryMember::Attrs),
                    index: 0,
                    ..
                }),
            ]
        ),
        "{error:?}"
    );
}

#[test]
fn only_a_temporal_query_names_the_scope_in_attrs() {
    let temporal = QueryDocument::temporal_builder(TemporalQuery::after("2018-08-01T12:00:00Z".parse().unwrap()))
        .attrs(["speed", "scope"])
        .build()
        .unwrap();
    assert_eq!(
        temporal.attrs(),
        [
            TemporalAttributeName::from("speed".parse::<AttributeName>().unwrap()),
            TemporalAttributeName::Scope
        ]
    );
    let text = temporal.render().to_string();
    assert_eq!(
        text,
        r#"{"type":"Query","temporalQ":{"timerel":"after","timeAt":"2018-08-01T12:00:00Z"},"attrs":["speed","scope"]}"#
    );
    assert_eq!(read::<TemporalEvolutionQuery>(&text).unwrap(), temporal);
    let error = QueryDocument::<EntityQuery>::builder().attrs(["speed", "scope"]).build().unwrap_err();
    assert!(
        matches!(
            error.problems(),
            [Problem::Member(MemberProblem::InvalidAttributeName {
                member: SnapshotField::Query(QueryMember::Attrs),
                index: 1,
                ..
            })]
        ),
        "{error:?}"
    );
    assert!(read::<EntityQuery>(r#"{"type":"Query","attrs":["scope"]}"#).is_err());
}

#[test]
fn an_empty_dataset_id_list_round_trips_and_differs_from_none() {
    let text = r#"{"type":"Query","datasetId":[]}"#;
    let query = read::<EntityQuery>(text).unwrap();
    assert_eq!(query.dataset_ids().map(<[_]>::len), Some(0));
    assert_eq!(query.render().to_string(), text);
    assert_eq!(read::<EntityQuery>(r#"{"type":"Query"}"#).unwrap().dataset_ids(), None);
}

#[test]
fn an_entity_type_given_as_text_selects_that_type_and_is_checked_when_built() {
    let query = QueryDocument::builder().entities(["Vehicle"]).build().unwrap();
    assert_eq!(query.render().to_string(), r#"{"type":"Query","entities":[{"type":"Vehicle"}]}"#);
    let error = QueryDocument::builder().entities(["Vehicle", "Car;Bus"]).build().unwrap_err();
    assert!(
        matches!(
            error.problems(),
            [Problem::Member(MemberProblem::InvalidSelectedType {
                member: SnapshotField::Query(QueryMember::Entities),
                index: 1,
                ..
            })]
        ),
        "{error:?}"
    );
}

#[test]
fn a_query_may_write_the_keywords_for_its_type_and_the_types_of_its_selectors() {
    let aliased = r#"{"@type":"Query","entities":[{"@type":"Building"}]}"#;
    let terms = r#"{"type":"Query","entities":[{"type":"Building"}]}"#;
    assert_eq!(read::<EntityQuery>(aliased).unwrap().render().to_string(), terms);
}
