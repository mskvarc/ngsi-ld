use crate::{
    answering::{answered, answered_on, assert_reads_back, exchanged_on},
    documents::{
        aggregating_window,
        returned_registration,
        returned_subscription,
        simplified_vehicle,
        simplified_vehicle_feature,
        speed_evolution,
        speed_maximum,
        speed_values,
        user_context,
        vehicle_feature,
        window,
    },
    fixtures::{covered, endpoint, entity_map_location, fast_vehicles, returned_vehicle, vehicles},
};
use bytes::Bytes;
use headers::Header;
use http::{
    HeaderValue,
    Response,
    header::{CONTENT_TYPE, LINK},
};
use iri_rs::IriRefBuf;
use ngsi_ld::{
    http::{
        Page,
        ResponseContext,
        ResultStatus,
        headers::{Link, LinkValue, NgsiLdWarning, NgsiLdWarnings, RelationType, SpecVersion, WarningCode},
        operation::{
            Aggregated,
            GeoJson,
            NormalizedTemporal,
            OnSnapshot,
            Operation,
            PageRequest,
            QueryEntities,
            QueryRegistrations,
            QuerySubscriptions,
            QueryTemporalEvolution,
            Simplified,
            SimplifiedTemporal,
        },
    },
    model::{Context, Feature, Lossless, Tenant},
    scripted::{Answer, Answerable},
    snapshot::SnapshotId,
    subscription::{EntitySubscription, RegistrationSubscription},
};
use pretty_assertions::assert_eq;
use std::fmt::Debug;
use url::Url;

/// The URL of the page of the query at `offset`.
fn page_at(offset: u32) -> Url {
    Url::parse(&format!("http://broker.test/ngsi-ld/v1/entities?type=Vehicle&offset={offset}")).unwrap()
}

/// Builds the page `builder` starts as the third of four, with the total and the links to the first, previous, next
/// and last pages.
macro_rules! linked {
    ($builder:expr) => {
        $builder.total(8).first(page_at(0)).prev(page_at(2)).next(page_at(6)).last(page_at(6)).build()
    };
}

/// A page of `items`, the third of four, with the total and the links to the first, previous, next and last pages.
fn linked_page<T>(items: impl IntoIterator<Item = T>) -> Page<T> {
    linked!(Page::builder().items(items))
}

/// A page of the Features `features`, the third of four, with the total, the links to the first, previous, next and
/// last pages, and `context` as the `@context` of the `FeatureCollection` as a whole.
fn linked_feature_collection<E>(features: impl IntoIterator<Item = Feature<E>>, context: Context) -> Page<Feature<E>> {
    linked!(Page::builder().items(features).context(context))
}

/// The id of the first vehicle of a page.
const A: &str = "urn:ngsi-ld:Vehicle:A4567";
/// The id of the second vehicle of a page.
const B: &str = "urn:ngsi-ld:Vehicle:B9211";

#[test]
fn query_entities_reads_back_a_linked_page_of_normalized_and_of_concise_entities() {
    let vehicles = vehicles();
    for form in [Lossless::Normalized, Lossless::Concise] {
        let query = QueryEntities::builder().entity_type(&vehicles).format(form).build();
        assert_reads_back(&query, &linked_page([returned_vehicle(A, 80), returned_vehicle(B, 95)]));
    }
}

#[test]
fn query_entities_reads_back_a_linked_page_of_simplified_entities() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Simplified).build();
    assert_reads_back(&query, &linked_page([simplified_vehicle(A, 80), simplified_vehicle(B, 95)]));
}

#[test]
fn query_entities_reads_back_a_linked_feature_collection_with_its_context() {
    let vehicles = vehicles();
    for form in [Lossless::Normalized, Lossless::Concise] {
        let query = QueryEntities::builder()
            .entity_type(&vehicles)
            .format(GeoJson { form, geometry_property: None })
            .build();
        assert_reads_back(
            &query,
            &linked_feature_collection([vehicle_feature(A, 80), vehicle_feature(B, 95)], user_context()),
        );
    }
}

#[test]
fn query_entities_reads_back_a_linked_feature_collection_of_simplified_entities_with_its_context() {
    let vehicles = vehicles();
    let query = QueryEntities::builder()
        .entity_type(&vehicles)
        .format(GeoJson {
            form: Simplified,
            geometry_property: None,
        })
        .build();
    let page = linked_feature_collection([simplified_vehicle_feature(A, 80), simplified_vehicle_feature(B, 95)], user_context());
    assert_reads_back(&query, &page);
}

#[test]
fn query_entities_reads_back_the_headers_of_a_page() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    for status in [ResultStatus::Ok, ResultStatus::Created, ResultStatus::NonAuthoritativeInformation] {
        let page = Page::builder()
            .items(fast_vehicles(2).into_items())
            .status(status)
            .entity_map(entity_map_location())
            .preference_applied(SpecVersion::with_patch(1, 8, 1))
            .warnings(NgsiLdWarnings::new(NgsiLdWarning::new(WarningCode::ResponseIsStale)))
            .build();
        assert_reads_back(&query, &page);
    }
}

/// A `Link` field line linking the previous and the next page of the query, as a broker writes it.
const PAGINATION_LINE: &str = r#"</ngsi-ld/v1/entities?type=Vehicle&offset=2>; rel="prev", </ngsi-ld/v1/entities?type=Vehicle&offset=6>; rel="next""#;

/// A `Link` field line holding a link-value that cannot be read.
const MALFORMED_LINE: &str = "garbage";

/// The link-value to `target` under the relation `rel`.
fn link_value(target: &Url, rel: RelationType) -> LinkValue {
    LinkValue::builder(IriRefBuf::new(target.as_str().to_owned()).unwrap()).rel(rel).build()
}

/// The field lines of `links`, in order.
fn field_lines(links: &[Link]) -> Vec<HeaderValue> {
    let mut encoded = Vec::new();
    for link in links {
        link.encode(&mut encoded);
    }
    encoded
}

#[test]
fn the_link_lines_a_page_could_not_read_are_not_written_so_they_do_not_read_back() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let sent = query.to_request(&endpoint()).unwrap();
    let received = Response::builder()
        .header(CONTENT_TYPE, "application/json")
        .header(LINK, PAGINATION_LINE)
        .header(LINK, MALFORMED_LINE)
        .body(Bytes::from_static(b"[]"))
        .unwrap();
    let page = query.decode(&ResponseContext::new(&sent), received).unwrap();
    assert_eq!(page.unread_links(), [HeaderValue::from_static(MALFORMED_LINE)]);
    let (request, answer) = exchanged_on(endpoint(), &query, Answer::outcome(page));
    let pagination = Link::try_from_values(vec![link_value(&page_at(2), RelationType::Prev), link_value(&page_at(6), RelationType::Next)]).unwrap();
    let expected = field_lines(&[pagination, Link::try_core_context().unwrap()]);
    assert_eq!(answer.headers().get_all(LINK).iter().collect::<Vec<_>>(), expected.iter().collect::<Vec<_>>());
    let read = query.decode(&ResponseContext::new(&request), answer).unwrap();
    assert_eq!(read.unread_links(), [] as [HeaderValue; 0]);
    assert_eq!((read.prev(), read.next()), (Some(&page_at(2)), Some(&page_at(6))));
}

/// The URL of the page of the instances of the temporal query after or before the instance at `offset`.
fn instances_at(offset: u32) -> Url {
    Url::parse(&format!(
        "http://broker.test/ngsi-ld/v1/temporal/entities?type=Vehicle&timerel=after&timeAt=2018-08-01T12%3A00%3A00Z&offsetN={offset}"
    ))
    .unwrap()
}

/// Asserts that `query` reads back a temporal page of `items` answered 200, and answered 206 with the range it covers
/// and the links to the neighbouring pages of the instances.
fn assert_temporal_pages_read_back<T: Clone + Debug + PartialEq>(query: &impl Answerable<Outcome = Page<T>>, items: impl Fn() -> [T; 2]) {
    assert_reads_back(query, &linked_page(items()));
    let partial = Page::builder()
        .items(items())
        .status(ResultStatus::PartialContent(covered()))
        .interval_after(instances_at(2))
        .interval_before(instances_at(0))
        .build();
    assert_reads_back(query, &partial);
}

#[test]
fn query_temporal_evolution_reads_back_a_whole_and_a_partial_page_in_every_temporal_representation() {
    let (vehicles, window, aggregating) = (vehicles(), window(), aggregating_window());
    let normalized = QueryTemporalEvolution::builder()
        .entity_type(&vehicles)
        .temporal_q(&window)
        .format(NormalizedTemporal)
        .build();
    assert_temporal_pages_read_back(&normalized, || [speed_evolution(A), speed_evolution(B)]);
    let simplified = QueryTemporalEvolution::builder()
        .entity_type(&vehicles)
        .temporal_q(&window)
        .format(SimplifiedTemporal)
        .build();
    assert_temporal_pages_read_back(&simplified, || [speed_values(A), speed_values(B)]);
    let aggregated = QueryTemporalEvolution::builder()
        .entity_type(&vehicles)
        .temporal_q(&aggregating)
        .format(Aggregated)
        .build();
    assert_temporal_pages_read_back(&aggregated, || [speed_maximum(A), speed_maximum(B)]);
}

/// Asserts that the page `query` links as `next` reads back a temporal page of `items` answered 200, and answered 206
/// with the range it covers and the links to the neighbouring pages of the instances.
fn assert_next_temporal_pages_read_back<T: Clone + Debug + PartialEq>(query: &impl Answerable<Outcome = Page<T>>, items: impl Fn() -> [T; 2])
where
    for<'p> PageRequest<'p, T>: Answerable<Outcome = Page<T>>,
{
    let first = answered(query, Answer::outcome(linked_page(items()))).unwrap();
    let next = first.next_page().unwrap();
    assert_temporal_pages_read_back(&next, items);
}

#[test]
fn the_next_page_of_a_temporal_query_reads_back_whole_and_partial_in_every_temporal_representation() {
    let (vehicles, window, aggregating) = (vehicles(), window(), aggregating_window());
    let normalized = QueryTemporalEvolution::builder()
        .entity_type(&vehicles)
        .temporal_q(&window)
        .format(NormalizedTemporal)
        .build();
    assert_next_temporal_pages_read_back(&normalized, || [speed_evolution(A), speed_evolution(B)]);
    let simplified = QueryTemporalEvolution::builder()
        .entity_type(&vehicles)
        .temporal_q(&window)
        .format(SimplifiedTemporal)
        .build();
    assert_next_temporal_pages_read_back(&simplified, || [speed_values(A), speed_values(B)]);
    let aggregated = QueryTemporalEvolution::builder()
        .entity_type(&vehicles)
        .temporal_q(&aggregating)
        .format(Aggregated)
        .build();
    assert_next_temporal_pages_read_back(&aggregated, || [speed_maximum(A), speed_maximum(B)]);
}

#[test]
fn query_subscriptions_reads_back_a_linked_page_of_each_kind_of_subscription() {
    assert_reads_back(
        &QuerySubscriptions::<EntitySubscription>::default(),
        &linked_page([returned_subscription(), returned_subscription()]),
    );
    assert_reads_back(
        &QuerySubscriptions::<RegistrationSubscription>::default(),
        &linked_page([returned_subscription(), returned_subscription()]),
    );
}

#[test]
fn query_registrations_reads_back_a_linked_page_of_registrations() {
    let vehicles = "Vehicle".parse().unwrap();
    let query = QueryRegistrations::builder().entity_type(&vehicles).build();
    assert_reads_back(&query, &linked_page([returned_registration(), returned_registration()]));
}

#[test]
fn a_query_on_a_snapshot_reads_back_the_page_of_the_query_on_that_snapshot() {
    let (vehicles, snapshot) = (vehicles(), "urn:ngsi-ld:Snapshot:1".parse::<SnapshotId>().unwrap());
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let on_snapshot = OnSnapshot::new(&snapshot, &query);
    let page = answered(&on_snapshot, Answer::outcome(linked_page(fast_vehicles(2).into_items()))).unwrap();
    let scripted = linked_page(fast_vehicles(2).into_items());
    assert_eq!(page.items(), scripted.items());
    assert_eq!(page.total(), scripted.total());
    assert_eq!(
        (page.first(), page.prev(), page.next(), page.last()),
        (scripted.first(), scripted.prev(), scripted.next(), scripted.last())
    );
    assert_eq!(page.snapshot(), Some(&snapshot));
}

#[test]
fn a_tenanted_endpoint_answers_the_page_scripted_on_its_tenant() {
    let (vehicles, tenant) = (vehicles(), "fleet".parse::<Tenant>().unwrap());
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    // The endpoint owns its tenant, and the comparison keeps the tenant expected.
    let page = answered_on(endpoint().with_tenant(tenant.clone()), &query, Answer::outcome(fast_vehicles(2))).unwrap();
    assert_eq!(page.items(), fast_vehicles(2).items());
    assert_eq!(page.total(), Some(2));
    assert_eq!(page.tenant(), Some(&tenant));
}
