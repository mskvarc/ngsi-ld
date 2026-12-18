//! Every type (`*`) and whole id patterns on the temporal query, Purge Entities, the entity map creations and the
//! registration query (Tables 6.18.3.2-1, 6.4.3.3-1, 6.8.3.2-1, clause 5.14.4.3); the query string of a temporal query
//! through either binding (Table 6.18.3.2-1, clause 6.24.3.1); and the `Query` document a POST query sends as its body
//! (clause 5.2.23).

use crate::{fixtures::endpoint, query_vehicles, temporal_fixtures::query_string};
use iri_rs::iri;
use ngsi_ld::{
    http::{
        RequestError,
        operation::{
            Aggregated,
            ArgumentError,
            CreateEntityMap,
            EntityMapRequest,
            NormalizedTemporal,
            Operation,
            PurgeEntities,
            QueryMethod,
            QueryRegistrations,
            QueryTemporalEvolution,
            RepresentationSpelling,
            RepresentationToken,
            ResultsCount,
            Simplified,
            SimplifiedTemporal,
            SystemAttributes,
        },
    },
    model::EntityId,
    query::{
        EntitySplitting,
        IdPattern,
        Join,
        Locality,
        SelectorType,
        temporal_query::{TemporalProperty, TemporalQuery},
        type_selection::TypeSelection,
    },
};
use pretty_assertions::assert_eq;
use std::{
    num::{NonZeroU32, NonZeroU64},
    str,
};

/// A GET query of the temporal evolution of `entity_type`, within `temporal_q`, with no other parameter.
fn temporal_query<'a, F>(entity_type: Option<&'a SelectorType>, temporal_q: &'a TemporalQuery, format: F) -> QueryTemporalEvolution<'a, F> {
    QueryTemporalEvolution::builder()
        .maybe_entity_type(entity_type)
        .temporal_q(temporal_q)
        .format(format)
        .build()
}

/// A purge of `entity_type`, with no other parameter.
fn purge(entity_type: Option<&SelectorType>) -> PurgeEntities<'_> {
    PurgeEntities::builder().maybe_entity_type(entity_type).build()
}

#[test]
fn a_temporal_query_sends_every_type_a_whole_id_pattern_the_whole_temporal_query_and_both_representation_parameters() {
    let every = SelectorType::All;
    let pattern: IdPattern = "^urn:ngsi-ld:Vehicle:A.*$|^urn:ngsi-ld:Vehicle:B.*$".parse().unwrap();
    let window = TemporalQuery::between("2024-05-01T10:00:00Z".parse().unwrap(), "2024-05-02T10:00:00Z".parse().unwrap())
        .with_time_property(TemporalProperty::ModifiedAt)
        .with_last_n(NonZeroU64::new(4).unwrap())
        .with_aggregation_methods("min,max".parse().unwrap())
        .with_aggregation_period("PT1H".parse().unwrap());
    let mut query = temporal_query(Some(&every), &window, Aggregated);
    query.id_pattern = Some(&pattern);
    query.limit = Some(5);
    query.count = ResultsCount::Include;
    query.system_attributes = SystemAttributes::Include;
    query.spelling = RepresentationSpelling::default().format_over_options(RepresentationToken::TemporalValues);
    assert_eq!(
        query_string(&query).as_deref(),
        Some(concat!(
            "type=*&idPattern=%5Eurn%3Angsi-ld%3AVehicle%3AA.%2A%24%7C%5Eurn%3Angsi-ld%3AVehicle%3AB.%2A%24",
            "&timerel=between&timeAt=2024-05-01T10%3A00%3A00Z&endTimeAt=2024-05-02T10%3A00%3A00Z&timeproperty=modifiedAt",
            "&lastN=4&aggrMethods=min,max&aggrPeriodDuration=PT1H&format=aggregatedValues&options=temporalValues,sysAttrs",
            "&limit=5&count=true",
        ))
    );
    let mut distributed = query;
    distributed.locality = Locality::Distributed;
    assert!(matches!(
        distributed.to_request(&endpoint()),
        Err(RequestError::Argument(ArgumentError::AllTypesNotLocal))
    ));
}

/// The query string of a POST temporal query holds only what its `Query` body cannot (clause 6.24.3.1).
#[test]
fn a_post_temporal_query_sends_only_what_its_body_cannot_hold_in_the_query_string() {
    let vehicle: SelectorType = "Vehicle".parse().unwrap();
    let window = TemporalQuery::after("2024-05-01T10:00:00Z".parse().unwrap());
    let mut query = temporal_query(Some(&vehicle), &window, SimplifiedTemporal);
    query.system_attributes = SystemAttributes::Include;
    query.limit = Some(5);
    query.offset = Some(10);
    query.count = ResultsCount::Include;
    query.locality = Locality::Local;
    query.method = QueryMethod::Post;
    assert_eq!(
        query_string(&query).as_deref(),
        Some("format=temporalValues&options=sysAttrs&limit=5&offset=10&count=true&local=true")
    );
}

#[test]
fn a_purge_of_every_type_is_local_and_takes_a_whole_id_pattern() {
    let every = SelectorType::All;
    assert_eq!(query_string(&purge(Some(&every))).as_deref(), Some("type=*"));
    let mut distributed = purge(Some(&every));
    distributed.locality = Locality::Distributed;
    assert!(matches!(
        distributed.to_request(&endpoint()),
        Err(RequestError::Argument(ArgumentError::AllTypesNotLocal))
    ));
    let vehicle: SelectorType = "Vehicle".parse().unwrap();
    let pattern: IdPattern = "^a$|^b$".parse().unwrap();
    let mut patterned = purge(Some(&vehicle));
    patterned.id_pattern = Some(&pattern);
    assert_eq!(query_string(&patterned).as_deref(), Some("type=Vehicle&idPattern=%5Ea%24%7C%5Eb%24"));
}

#[test]
fn an_entity_map_creation_and_a_registration_query_take_every_type_and_a_whole_id_pattern() {
    let every = SelectorType::All;
    let pattern: IdPattern = "^a$|^b$".parse().unwrap();
    let mut creation = CreateEntityMap::default();
    creation.entity_type = Some(&every);
    creation.id_pattern = Some(&pattern);
    assert_eq!(query_string(&creation).as_deref(), Some("type=*&idPattern=%5Ea%24%7C%5Eb%24"));
    let vehicles: TypeSelection = "Vehicle".parse().unwrap();
    let mut registrations = QueryRegistrations::default();
    registrations.entity_type = Some(&vehicles);
    registrations.id_pattern = Some(&pattern);
    assert_eq!(query_string(&registrations).as_deref(), Some("type=Vehicle&idPattern=%5Ea%24%7C%5Eb%24"));
}

#[test]
fn a_post_query_sends_its_parameters_as_a_query_document_body() {
    let vehicle: SelectorType = "Vehicle".parse().unwrap();
    let ids = [EntityId::from(iri!("urn:ngsi-ld:Vehicle:A4567"))];
    let contained_by = ids.clone();
    let entity_map = EntityMapRequest::returned_for("PT1H".parse().unwrap());
    let mut query = query_vehicles(Some(&vehicle), None, Simplified);
    query.ids = &ids;
    query.join = Some(Join::Flat);
    query.join_level = NonZeroU32::new(2);
    query.contained_by = &contained_by;
    query.split_entities = EntitySplitting::Whole;
    query.entity_map = Some(&entity_map);
    query.method = QueryMethod::Post;
    let request = query.to_request(&endpoint()).unwrap();
    assert_eq!(
        str::from_utf8(request.body()).unwrap(),
        concat!(
            r#"{"type":"Query","entities":[{"type":"Vehicle","id":"urn:ngsi-ld:Vehicle:A4567"}],"containedBy":["urn:ngsi-ld:Vehicle:A4567"],"#,
            r#""entityMap":true,"entityMapLifetime":"PT1H","join":"flat","joinLevel":2,"splitEntities":false}"#
        )
    );
    let window = TemporalQuery::after("2024-05-01T10:00:00Z".parse().unwrap());
    let mut temporal = temporal_query(Some(&vehicle), &window, NormalizedTemporal);
    temporal.method = QueryMethod::Post;
    let request = temporal.to_request(&endpoint()).unwrap();
    let body = str::from_utf8(request.body()).unwrap();
    assert_eq!(
        body,
        r#"{"type":"Query","entities":[{"type":"Vehicle"}],"temporalQ":{"timerel":"after","timeAt":"2024-05-01T10:00:00Z"}}"#
    );
}
