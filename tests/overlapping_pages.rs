//! Walks over overlapping pages (clauses 5.5.9.1 and 5.5.9.2), and walks that stop and resume: the exact requests of a
//! client, and what it hands out while the broker changes. Everything runs in memory, with no socket.
#![cfg(feature = "http")]

use crate::fleet::{Fleet, Unreachable, client, vehicle_id, vehicle_ids};
use headers::Header;
use ngsi_ld::{
    client::{ClientError, Pages, Transport},
    http::{
        RequestError,
        headers::{NgsiLdResultsCount, NgsiLdSnapshot, NgsiLdTenant},
        operation::{ArgumentError, QueryMethod, ResultsCount},
    },
    model::{EntityId, ErrorType, SimplifiedEntity, Tenant, evolution::AggregationMethod},
    query::{
        Join,
        projection::{self, EntityMember},
        q,
        temporal_query,
    },
    snapshot::SnapshotId,
};
use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::timeout;

/// A broker of vehicles that changes between two requests.
#[cfg(test)]
#[path = "overlapping_pages/fleet.rs"]
mod fleet;

/// The ids of the vehicles `pages` hands out, in that order.
async fn ids<T: Transport<Error = Unreachable>>(pages: Pages<'_, T, SimplifiedEntity>) -> Vec<EntityId> {
    pages.try_collect().await.unwrap().into_iter().map(|vehicle| vehicle.id).collect()
}

#[tokio::test]
async fn each_page_is_asked_for_in_the_order_of_the_ids_from_before_the_end_of_the_last_one() {
    let fleet = Fleet::of(10);
    let client = client(&fleet);
    let pages = client
        .entities()
        .query_simplified()
        .entity_type("Vehicle")
        .q(q::attr("speed").gt(50))
        .limit(4)
        .overlapping_pages()
        .unwrap();
    assert_eq!(ids(pages).await, vehicle_ids(0..10));
    let query = "type=Vehicle&q=speed%3E50&orderBy=id&format=simplified&limit=4";
    assert_eq!(
        fleet.requested(),
        [0, 2, 4, 6, 8, 9].map(|offset| format!("GET /ngsi-ld/v1/entities?{query}&offset={offset}&local=true"))
    );
}

#[tokio::test]
async fn a_query_by_post_repeats_its_body_and_names_the_offset_in_the_query_string() {
    let fleet = Fleet::of(6);
    let client = client(&fleet);
    let pages = client
        .entities()
        .query_simplified()
        .entity_type("Vehicle")
        .limit(4)
        .method(QueryMethod::Post)
        .overlapping_pages()
        .unwrap();
    assert_eq!(ids(pages).await, vehicle_ids(0..6));
    assert_eq!(
        fleet.requested(),
        [0, 2, 4, 5].map(|offset| format!("POST /ngsi-ld/v1/entityOperations/query?format=simplified&limit=4&offset={offset}&local=true"))
    );
    let body = json!({"type": "Query", "entities": [{"type": "Vehicle"}], "ordering": {"orderBy": ["id"]}});
    assert!(
        fleet
            .requests()
            .iter()
            .all(|request| serde_json::from_slice::<Value>(request.body()).unwrap() == body)
    );
}

#[tokio::test]
async fn every_representation_that_holds_the_ids_is_walked() {
    let fleet = Fleet::of(6);
    let client = client(&fleet);
    let entities = client.entities();
    let normalized = entities.query().entity_type("Vehicle").limit(4).overlapping_pages().unwrap();
    let every: Vec<EntityId> = normalized.try_collect().await.unwrap().into_iter().map(|vehicle| vehicle.id).collect();
    assert_eq!(every, vehicle_ids(0..6));
    let features = entities.query_geo_json().entity_type("Vehicle").limit(4).overlapping_pages().unwrap();
    let every: Vec<EntityId> = features.try_collect().await.unwrap().into_iter().map(|feature| feature.entity.id).collect();
    assert_eq!(every, vehicle_ids(0..6));
    let features = entities
        .query_geo_json_simplified()
        .entity_type("Vehicle")
        .limit(4)
        .overlapping_pages()
        .unwrap();
    let every: Vec<EntityId> = features.try_collect().await.unwrap().into_iter().map(|feature| feature.entity.id).collect();
    assert_eq!(every, vehicle_ids(0..6));
}

#[tokio::test]
async fn the_temporal_evolution_of_entities_is_walked_in_every_representation() {
    let fleet = Fleet::of(6);
    let client = client(&fleet);
    let temporal = client.temporal();
    let since = temporal_query::after("2018-08-01T12:00:00Z".parse().unwrap());
    let normalized = temporal.query(since.clone()).entity_type("Vehicle").limit(4).overlapping_pages().unwrap();
    let every: Vec<EntityId> = normalized.try_collect().await.unwrap().into_iter().map(|vehicle| vehicle.id).collect();
    assert_eq!(every, vehicle_ids(0..6));
    let query = "type=Vehicle&timerel=after&timeAt=2018-08-01T12%3A00%3A00Z&orderBy=id&limit=4";
    assert_eq!(
        fleet.requested(),
        [0, 2, 4, 5].map(|offset| format!("GET /ngsi-ld/v1/temporal/entities?{query}&offset={offset}&local=true"))
    );
    let values = temporal
        .query_values(since.clone())
        .entity_type("Vehicle")
        .limit(4)
        .overlapping_pages()
        .unwrap();
    let every: Vec<EntityId> = values.try_collect().await.unwrap().into_iter().map(|vehicle| vehicle.id).collect();
    assert_eq!(every, vehicle_ids(0..6));
    let averages = since.aggregation_methods([AggregationMethod::Avg]);
    let aggregated = temporal.query_aggregated(averages).entity_type("Vehicle").limit(4).overlapping_pages().unwrap();
    let every: Vec<EntityId> = aggregated.try_collect().await.unwrap().into_iter().map(|vehicle| vehicle.id).collect();
    assert_eq!(every, vehicle_ids(0..6));
}

#[tokio::test]
async fn every_page_is_asked_for_on_the_tenant_and_the_snapshot_which_is_local_by_itself() {
    let fleet = Fleet::of(6);
    let client = client(&fleet);
    let snapshot: SnapshotId = "urn:ngsi-ld:Snapshot:1".parse().unwrap();
    let tenant: Tenant = "t1".parse().unwrap();
    let pages = client
        .on_snapshot(&snapshot)
        .entities()
        .query_simplified()
        .limit(4)
        .tenant(&tenant)
        .overlapping_pages()
        .unwrap();
    assert_eq!(ids(pages).await, vehicle_ids(0..6));
    assert_eq!(
        fleet.requested(),
        [0, 2, 4, 5].map(|offset| format!("GET /ngsi-ld/v1/entities?orderBy=id&format=simplified&limit=4&offset={offset}"))
    );
    assert!(
        fleet
            .requests()
            .iter()
            .all(|request| { request.headers()[NgsiLdTenant::name()] == "t1" && request.headers()[NgsiLdSnapshot::name()] == "urn:ngsi-ld:Snapshot:1" })
    );
}

#[tokio::test]
async fn no_vehicle_is_missed_when_others_are_deleted_where_the_links_miss_some() {
    let deleting = || Fleet::of(12).before_request(2, |vehicles| vehicles.retain(|&number| number > 3));
    let fleet = deleting();
    let linked = client(&fleet);
    let first = linked.entities().query_simplified().entity_type("Vehicle").limit(4).send().await.unwrap();
    assert_eq!(ids(linked.pages(first)).await, vehicle_ids((0..4).chain(8..12)));
    let fleet = deleting();
    let overlapping = client(&fleet);
    let pages = overlapping
        .entities()
        .query_simplified()
        .entity_type("Vehicle")
        .limit(4)
        .overlapping_pages()
        .unwrap();
    assert_eq!(ids(pages).await, vehicle_ids(0..12));
}

#[tokio::test]
async fn a_page_leaves_out_the_vehicles_handed_out_before_and_keeps_what_the_broker_answered_beside_them() {
    let fleet = Fleet::of(6);
    let client = client(&fleet).with_heads();
    let mut pages = client
        .entities()
        .query_simplified()
        .entity_type("Vehicle")
        .limit(4)
        .count(ResultsCount::Include)
        .overlapping_pages()
        .unwrap();
    let first = pages.next().await.unwrap().unwrap();
    assert_eq!(first.outcome.items().len(), 4);
    let second = pages.next().await.unwrap().unwrap();
    let held: Vec<&EntityId> = second.outcome.items().iter().map(|vehicle| &vehicle.id).collect();
    assert_eq!(held, [&vehicle_id(4), &vehicle_id(5)]);
    assert_eq!(second.outcome.total(), Some(6));
    assert!(second.head.typed::<NgsiLdResultsCount>().is_valid());
    assert!(pages.next().await.is_none());
}

#[tokio::test]
async fn an_empty_result_is_one_empty_page() {
    let fleet = Fleet::of(0);
    let client = client(&fleet);
    let mut pages = client.entities().query_simplified().entity_type("Vehicle").overlapping_pages().unwrap();
    assert_eq!(pages.next().await.unwrap().unwrap().items(), []);
    assert!(pages.next().await.is_none());
    assert_eq!(fleet.requests().len(), 1);
}

#[tokio::test]
async fn a_walk_over_overlapping_pages_that_stopped_resumes_at_the_same_page() {
    let fleet = Fleet::of(10).failing_requests([2, 3]);
    let client = client(&fleet);
    let mut pages = client
        .entities()
        .query_simplified()
        .entity_type("Vehicle")
        .limit(4)
        .overlapping_pages()
        .unwrap();
    let mut handed_out: Vec<EntityId> = Vec::new();
    let mut failures = 0;
    while let Some(page) = pages.next().await {
        match page {
            Ok(page) => handed_out.extend(page.into_items().into_iter().map(|vehicle| vehicle.id)),
            Err(error) => {
                assert_eq!(error.error_type(), Some(&ErrorType::InternalError));
                assert!(pages.next().await.is_none());
                failures += 1;
                pages.resume();
            }
        }
    }
    assert_eq!(failures, 2);
    assert_eq!(handed_out, vehicle_ids(0..10));
}

#[tokio::test]
async fn a_walk_through_the_links_that_stopped_resumes_at_the_same_page() {
    let fleet = Fleet::of(10).failing_requests([2]);
    let client = client(&fleet);
    let first = client.entities().query_simplified().entity_type("Vehicle").limit(4).send().await.unwrap();
    let mut pages = client.pages(first);
    assert_eq!(pages.next().await.unwrap().unwrap().items().len(), 4);
    assert!(pages.next().await.unwrap().is_err());
    assert!(pages.next().await.is_none());
    pages.resume();
    assert_eq!(ids(pages).await, vehicle_ids(4..10));
}

#[tokio::test]
async fn resuming_a_walk_that_did_not_stop_changes_nothing() {
    let fleet = Fleet::of(6);
    let client = client(&fleet);
    let mut pages = client
        .entities()
        .query_simplified()
        .entity_type("Vehicle")
        .limit(4)
        .overlapping_pages()
        .unwrap();
    pages.resume();
    pages.next().await.unwrap().unwrap();
    pages.resume();
    pages.next().await.unwrap().unwrap();
    pages.resume();
    assert!(pages.next().await.is_none());
    pages.resume();
    assert!(pages.next().await.is_none());
}

#[tokio::test]
async fn a_request_given_up_before_its_answer_is_sent_again() {
    let fleet = Fleet::of(10).hanging_requests([2]);
    let client = client(&fleet);
    let mut pages = client
        .entities()
        .query_simplified()
        .entity_type("Vehicle")
        .limit(4)
        .overlapping_pages()
        .unwrap();
    pages.next().await.unwrap().unwrap();
    assert!(timeout(Duration::from_millis(20), pages.next()).await.is_err());
    assert_eq!(ids(pages).await, vehicle_ids(4..10));
    let fleet = Fleet::of(10).hanging_requests([2]);
    let client = crate::client(&fleet);
    let first = client.entities().query_simplified().entity_type("Vehicle").limit(4).send().await.unwrap();
    let mut pages = client.pages(first);
    pages.next().await.unwrap().unwrap();
    assert!(timeout(Duration::from_millis(20), pages.next()).await.is_err());
    assert_eq!(ids(pages).await, vehicle_ids(4..10));
}

#[tokio::test]
async fn pages_that_never_overlap_are_an_error_and_no_shorter_result() {
    let fleet = Fleet::of(10).ignoring_the_offset();
    let client = client(&fleet);
    let pages = client
        .entities()
        .query_simplified()
        .entity_type("Vehicle")
        .limit(4)
        .overlapping_pages()
        .unwrap();
    let error = pages.try_collect().await.unwrap_err();
    assert!(matches!(error, ClientError::NoOverlap), "{error:?}");
    assert!(error.problem().is_none());
    assert!(error.head().is_none());
}

/// The argument the client refuses before sending.
fn refused<V>(walk: Result<V, ClientError<Unreachable>>) -> ArgumentError {
    match walk {
        Err(ClientError::Request(RequestError::Argument(error))) => error,
        Err(other) => panic!("refused for another reason: {other:?}"),
        Ok(_) => panic!("not refused"),
    }
}

#[tokio::test]
async fn arguments_whose_pages_cannot_overlap_are_refused_before_the_first_request() {
    let fleet = Fleet::of(10);
    let client = client(&fleet);
    for limit in [0, 1] {
        let walk = client
            .entities()
            .query()
            .entity_type("Vehicle")
            .limit(limit)
            .count(ResultsCount::Include)
            .overlapping_pages();
        assert_eq!(refused(walk), ArgumentError::OverlappingPagesOfOne);
        let since = temporal_query::after("2018-08-01T12:00:00Z".parse().unwrap());
        let walk = client
            .temporal()
            .query(since)
            .entity_type("Vehicle")
            .limit(limit)
            .count(ResultsCount::Include)
            .overlapping_pages();
        assert_eq!(refused(walk), ArgumentError::OverlappingPagesOfOne);
    }
    let walk = client
        .entities()
        .query()
        .entity_type("Vehicle")
        .join(Join::Flat)
        .join_level(1)
        .overlapping_pages();
    assert_eq!(refused(walk), ArgumentError::OverlappingFlatJoin);
    assert_eq!(fleet.requested(), [""; 0]);
}

#[tokio::test]
async fn pages_of_two_vehicles_are_the_smallest_that_overlap() {
    let fleet = Fleet::of(3);
    let client = client(&fleet);
    let pages = client
        .entities()
        .query_simplified()
        .entity_type("Vehicle")
        .limit(2)
        .overlapping_pages()
        .unwrap();
    assert_eq!(ids(pages).await, vehicle_ids(0..3));
}

#[tokio::test]
async fn arguments_a_single_query_refuses_are_refused_before_the_first_request() {
    let fleet = Fleet::of(10);
    let client = client(&fleet);
    let walk = client
        .entities()
        .query()
        .entity_type("Vehicle")
        .q(q::attr("not a name").exists())
        .overlapping_pages();
    assert!(matches!(refused(walk), ArgumentError::InvalidArgument { .. }));
    let walk = client
        .entities()
        .query()
        .entity_type("Vehicle")
        .pick(projection::attributes(["speed"]))
        .overlapping_pages();
    assert_eq!(refused(walk), ArgumentError::ProjectionRemovesMember { member: EntityMember::Id });
    assert_eq!(fleet.requested(), [""; 0]);
}

#[tokio::test]
async fn an_inline_join_is_walked() {
    let fleet = Fleet::of(6);
    let client = client(&fleet);
    let pages = client
        .entities()
        .query_simplified()
        .entity_type("Vehicle")
        .join(Join::Inline)
        .limit(4)
        .overlapping_pages()
        .unwrap();
    assert_eq!(ids(pages).await, vehicle_ids(0..6));
    assert!(fleet.requested().iter().all(|request| request.contains("join=inline")));
}
