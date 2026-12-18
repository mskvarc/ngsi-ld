use crate::{
    answering::exchanged_on,
    documents::returned_subscription,
    fixtures::{ROOT, context_id, fast_vehicles, refused, returned_vehicle, subscription_id, vehicle_id, vehicles},
};
use bytes::Bytes;
use headers::HeaderMapExt;
use http::{Response, StatusCode, header::LINK};
use iri_rs::IriRefBuf;
use ngsi_ld::{
    client::Client,
    http::{
        BatchOutcome,
        Endpoint,
        Page,
        ResponseContext,
        ResponseError,
        Retrieved,
        headers::{Accept, ContentType, Link, NgsiLdResultsCount, RelationType},
        operation::{
            DeleteEntity,
            ListContextDetails,
            Operation,
            QueryEntities,
            RetrieveAttributeValue,
            RetrieveEntity,
            RetrieveEntityTypeDetails,
            RetrieveSubscription,
            ServeContextDetails,
        },
    },
    model::{
        AttributeName,
        CORE_CONTEXT,
        Context,
        ContextMetadata,
        Entity,
        ErrorType,
        Lossless,
        NgsiLdMediaType,
        Output,
        ProblemDetails,
        RawJson,
        Representation,
        discovery::EntityTypeDetails,
    },
    query::{Quality, Weighted},
    scripted::{Answer, Expectation, Script},
    subscription::{EntitySubscription, Subscription},
};
use pretty_assertions::assert_eq;
use url::Url;

/// The URL of the `@context` of the client.
const CONTEXT: &str = "https://example.org/context.jsonld";

/// The endpoint the scripts answer as, asking for `accept` and naming `context` as the `@context` of the client.
fn endpoint_accepting(accept: Accept, context: Option<&str>) -> Endpoint {
    Endpoint::builder()
        .base_url(Url::parse(ROOT).unwrap())
        .maybe_context(context.map(|url| IriRefBuf::new(url.to_owned()).unwrap()))
        .accept(accept)
        .build()
        .unwrap()
}

/// Each endpoint asking for `application/ld+json`, with the URL of the `@context` an answer to it carries in its body:
/// the core context for an endpoint naming none, and else the `@context` of the client, which its requests name in a
/// `Link`.
fn json_ld_endpoints() -> [(Endpoint, &'static str); 2] {
    [
        (endpoint_accepting(Accept::new(NgsiLdMediaType::JsonLd), None), CORE_CONTEXT.as_str()),
        (endpoint_accepting(Accept::new(NgsiLdMediaType::JsonLd), Some(CONTEXT)), CONTEXT),
    ]
}

/// The `@context` that is the reference `url`.
fn context(url: &str) -> Context {
    Context::from(IriRefBuf::new(url.to_owned()).unwrap())
}

/// The vehicle `id` with the speed `speed`, as a broker returns it with `url` as its `@context`.
fn vehicle_with_context(id: &str, speed: u32, url: &str) -> Entity<Output> {
    let mut vehicle = returned_vehicle(id, speed);
    vehicle.context = Some(context(url));
    vehicle
}

/// The targets of the context link-values of the `Link` of `response`.
fn context_links(response: &Response<Bytes>) -> Vec<String> {
    response
        .headers()
        .typed_get::<Link>()
        .map(|link| link.context_urls().map(|url| url.as_str().to_owned()).collect())
        .unwrap_or_default()
}

/// Asserts that `response` is `application/ld+json` without a context link, and returns its body as text.
fn json_ld_body(response: &Response<Bytes>) -> &str {
    assert_eq!(
        response.headers().typed_get::<ContentType>(),
        Some(ContentType::NgsiLd(NgsiLdMediaType::JsonLd))
    );
    assert_eq!(context_links(response), Vec::<String>::new());
    str::from_utf8(response.body()).unwrap()
}

/// Asserts that `response` is `application/json` with the context link naming `url` alone and the body `body`.
fn assert_json_linked_to(response: &Response<Bytes>, url: &str, body: &str) {
    assert_eq!(response.headers().typed_get::<ContentType>(), Some(ContentType::NgsiLd(NgsiLdMediaType::Json)));
    assert_eq!(
        response.headers().typed_get::<Link>(),
        Some(Link::try_json_ld_context(IriRefBuf::new(url.to_owned()).unwrap()).unwrap())
    );
    assert_eq!(str::from_utf8(response.body()).unwrap(), body);
}

/// The URL of the page of the query at `offset`.
fn page_at(offset: u32) -> Url {
    Url::parse(&format!("http://broker.test/ngsi-ld/v1/entities?type=Vehicle&offset={offset}")).unwrap()
}

#[test]
fn a_retrieved_entity_asked_for_in_json_ld_carries_the_context_last_in_its_body() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    for (endpoint, url) in json_ld_endpoints() {
        let answer = Answer::outcome(Retrieved::builder().body(returned_vehicle(id.as_str(), 80)).build());
        let (request, response) = exchanged_on(endpoint, &retrieve, answer);
        assert_eq!(request.headers().contains_key(LINK), url == CONTEXT);
        let expected = vehicle_with_context(id.as_str(), 80, url);
        assert_eq!(json_ld_body(&response), expected.render(Representation::Normalized).to_string());
        let read = retrieve.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read.body(), &expected);
    }
}

#[test]
fn a_page_of_entities_asked_for_in_json_ld_carries_the_context_in_each_entity() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    for (endpoint, url) in json_ld_endpoints() {
        let (request, response) = exchanged_on(endpoint, &query, Answer::outcome(fast_vehicles(2)));
        assert_eq!(response.headers().typed_get::<NgsiLdResultsCount>(), Some(NgsiLdResultsCount::new(2)));
        let expected = [
            vehicle_with_context("urn:ngsi-ld:Vehicle:A4567", 80, url),
            vehicle_with_context("urn:ngsi-ld:Vehicle:B9211", 95, url),
        ];
        let rendered = RawJson::array(expected.iter().map(|vehicle| vehicle.render(Representation::Normalized)));
        assert_eq!(json_ld_body(&response), rendered.to_string());
        let read = query.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read.items(), expected.as_slice());
        assert_eq!(read.total(), Some(2));
    }
}

#[test]
fn a_linked_page_asked_for_in_json_ld_keeps_its_pagination_links_beside_no_context_link() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    for (endpoint, url) in json_ld_endpoints() {
        let page = Page::builder()
            .items([returned_vehicle("urn:ngsi-ld:Vehicle:A4567", 80)])
            .first(page_at(0))
            .next(page_at(4))
            .build();
        let (request, response) = exchanged_on(endpoint, &query, Answer::outcome(page));
        let link = response.headers().typed_get::<Link>().unwrap();
        let values: Vec<_> = link
            .values()
            .iter()
            .map(|value| (value.rels().to_vec(), value.target().as_str().to_owned()))
            .collect();
        assert_eq!(
            values,
            vec![
                (vec![RelationType::First], page_at(0).to_string()),
                (vec![RelationType::Next], page_at(4).to_string()),
            ]
        );
        let expected = [vehicle_with_context("urn:ngsi-ld:Vehicle:A4567", 80, url)];
        let rendered = RawJson::array(expected.iter().map(|vehicle| vehicle.render(Representation::Normalized)));
        assert_eq!(json_ld_body(&response), rendered.to_string());
        let read = query.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read.items(), expected.as_slice());
        assert_eq!((read.first(), read.next()), (Some(&page_at(0)), Some(&page_at(4))));
    }
}

#[test]
fn an_attribute_value_asked_for_in_json_ld_stays_json_with_a_context_link() {
    let (id, name) = (vehicle_id(), "address".parse::<AttributeName>().unwrap());
    let retrieve = RetrieveAttributeValue::builder().id(&id).name(&name).build();
    let value = r#"{"street":"Grote Markt","city":"Brussels"}"#;
    for (endpoint, url) in json_ld_endpoints() {
        let answer = Answer::outcome(Retrieved::builder().body(value.parse::<RawJson>().unwrap()).build());
        let (request, response) = exchanged_on(endpoint, &retrieve, answer);
        assert_json_linked_to(&response, url, value);
        let read = retrieve.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read.body(), &value.parse::<RawJson>().unwrap());
    }
}

/// The metadata of the stored `@context` cached from `url`.
fn cached(url: &str) -> ContextMetadata {
    ContextMetadata::parse(&format!(
        r#"{{"URL":"{url}","localId":"urn:ngsi-ld:context:c1","kind":"Cached","createdAt":"2024-05-01T10:00:00Z","numberOfHits":3}}"#
    ))
    .unwrap()
}

#[test]
fn the_metadata_of_a_stored_context_asked_for_in_json_ld_stays_json_with_a_context_link() {
    let id = context_id();
    let serve = ServeContextDetails::builder().id(&id).build();
    for (endpoint, url) in json_ld_endpoints() {
        let (request, response) = exchanged_on(endpoint, &serve, Answer::outcome(cached(CONTEXT)));
        assert_json_linked_to(&response, url, &cached(CONTEXT).render().to_string());
        let read = serve.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read, cached(CONTEXT));
    }
}

#[test]
fn the_metadata_of_every_stored_context_asked_for_in_json_ld_stays_json_with_a_context_link() {
    let list = ListContextDetails::builder().build();
    let contexts = || vec![cached(CONTEXT), cached("https://example.org/other.jsonld")];
    for (endpoint, url) in json_ld_endpoints() {
        let (request, response) = exchanged_on(endpoint, &list, Answer::outcome(contexts()));
        let rendered = RawJson::array(contexts().iter().map(ContextMetadata::render));
        assert_json_linked_to(&response, url, &rendered.to_string());
        let read = list.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read, contexts());
    }
}

#[test]
fn a_subscription_asked_for_in_json_ld_carries_the_context_last_in_its_body() {
    let id = subscription_id();
    let retrieve = RetrieveSubscription::builder().id(&id).kind(EntitySubscription).build();
    for (endpoint, url) in json_ld_endpoints() {
        let (request, response) = exchanged_on(endpoint, &retrieve, Answer::outcome(returned_subscription()));
        let scripted = returned_subscription::<EntitySubscription>().render().to_string();
        let text = format!(r#"{},"@context":"{url}"}}"#, scripted.strip_suffix('}').unwrap());
        assert_eq!(json_ld_body(&response), text);
        let read = retrieve.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read, Subscription::<Output, EntitySubscription>::parse(&text).unwrap());
    }
}

#[test]
fn a_list_of_entity_types_asked_for_in_json_ld_carries_the_context_in_each_type() {
    let retrieve = RetrieveEntityTypeDetails::builder().build();
    let types = || {
        vec![
            EntityTypeDetails::parse(r#"{"id":"https://example.org/Vehicle","type":"EntityType","attributeNames":["speed"],"typeName":"Vehicle"}"#).unwrap(),
            EntityTypeDetails::parse(r#"{"id":"https://example.org/Bus","type":"EntityType","attributeNames":["speed"],"typeName":"Bus"}"#).unwrap(),
        ]
    };
    for (endpoint, url) in json_ld_endpoints() {
        let (request, response) = exchanged_on(endpoint, &retrieve, Answer::outcome(types()));
        let mut expected = types();
        for details in &mut expected {
            details.context = Some(context(url));
        }
        assert_eq!(
            json_ld_body(&response),
            RawJson::array(expected.iter().map(EntityTypeDetails::render)).to_string()
        );
        let read = retrieve.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read, expected);
    }
}

#[test]
fn an_entity_carrying_its_own_context_keeps_it_and_is_answered_in_json_ld_whatever_the_request_accepts() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let vehicle = vehicle_with_context(id.as_str(), 80, "https://example.org/vehicle.jsonld");
    for accept in [Accept::new(NgsiLdMediaType::Json), Accept::new(NgsiLdMediaType::JsonLd)] {
        let endpoint = endpoint_accepting(accept, Some(CONTEXT));
        // The answer owns its entity, and the comparison keeps the entity scripted.
        let (request, response) = exchanged_on(endpoint, &retrieve, Answer::outcome(Retrieved::builder().body(vehicle.clone()).build()));
        assert_eq!(json_ld_body(&response), vehicle.render(Representation::Normalized).to_string());
        let read = retrieve.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read.body(), &vehicle);
    }
}

#[test]
fn a_page_mixing_entities_with_and_without_a_context_gives_the_context_of_the_request_to_those_without() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let own = vehicle_with_context("urn:ngsi-ld:Vehicle:A4567", 80, "https://example.org/vehicle.jsonld");
    // The page owns its entities, and the comparison keeps the entity scripted.
    let page = Page::builder().items([own.clone(), returned_vehicle("urn:ngsi-ld:Vehicle:B9211", 95)]).build();
    let endpoint = endpoint_accepting(Accept::new(NgsiLdMediaType::Json), Some(CONTEXT));
    let (request, response) = exchanged_on(endpoint, &query, Answer::outcome(page));
    let expected = [own, vehicle_with_context("urn:ngsi-ld:Vehicle:B9211", 95, CONTEXT)];
    let rendered = RawJson::array(expected.iter().map(|vehicle| vehicle.render(Representation::Normalized)));
    assert_eq!(json_ld_body(&response), rendered.to_string());
    let read = query.decode(&ResponseContext::new(&request), response).unwrap();
    assert_eq!(read.items(), expected.as_slice());
}

#[test]
fn an_accept_that_does_not_weigh_json_ld_above_json_is_answered_with_a_link() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let half = Quality::try_from_thousandths(500).unwrap();
    let accepts = [
        Accept::new(NgsiLdMediaType::Json),
        Accept::in_order(NgsiLdMediaType::JsonLd, [NgsiLdMediaType::Json]),
        Accept::any(),
        Accept::try_from_entries([Weighted::new(NgsiLdMediaType::JsonLd).with_quality(half), Weighted::new(NgsiLdMediaType::Json)]).unwrap(),
    ];
    for accept in accepts {
        let endpoint = endpoint_accepting(accept, Some(CONTEXT));
        let answer = Answer::outcome(Retrieved::builder().body(returned_vehicle(id.as_str(), 80)).build());
        let (request, response) = exchanged_on(endpoint, &retrieve, answer);
        assert_eq!(response.headers().typed_get::<ContentType>(), Some(ContentType::NgsiLd(NgsiLdMediaType::Json)));
        assert_eq!(response.headers().typed_get::<Link>(), request.headers().typed_get::<Link>());
        let read = retrieve.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read.body(), &returned_vehicle(id.as_str(), 80));
    }
}

#[test]
fn an_accept_weighing_json_ld_above_json_is_answered_with_the_context_in_the_body() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let tenth = Quality::try_from_thousandths(100).unwrap();
    let accept = Accept::try_from_entries([Weighted::new(NgsiLdMediaType::Json).with_quality(tenth), Weighted::new(NgsiLdMediaType::JsonLd)]).unwrap();
    let answer = Answer::outcome(Retrieved::builder().body(returned_vehicle(id.as_str(), 80)).build());
    let (_, response) = exchanged_on(endpoint_accepting(accept, None), &retrieve, answer);
    let expected = vehicle_with_context(id.as_str(), 80, CORE_CONTEXT.as_str());
    assert_eq!(json_ld_body(&response), expected.render(Representation::Normalized).to_string());
}

#[test]
fn an_empty_page_asked_for_in_json_ld_stays_json_with_a_context_link() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    for (endpoint, url) in json_ld_endpoints() {
        let page = Page::builder().items(Vec::<Entity<Output>>::new()).total(0).build();
        let (request, response) = exchanged_on(endpoint, &query, Answer::outcome(page));
        assert_json_linked_to(&response, url, "[]");
        let read = query.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read.items(), []);
        assert_eq!(read.total(), Some(0));
    }
}

#[test]
fn an_empty_list_of_entity_types_asked_for_in_json_ld_stays_json_with_a_context_link() {
    let retrieve = RetrieveEntityTypeDetails::builder().build();
    for (endpoint, url) in json_ld_endpoints() {
        let (request, response) = exchanged_on(endpoint, &retrieve, Answer::outcome(Vec::new()));
        assert_json_linked_to(&response, url, "[]");
        let read = retrieve.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read, Vec::new());
    }
}

#[test]
fn a_problem_asked_for_in_json_ld_stays_json_without_a_context() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let details = ProblemDetails::builder()
        .error_type(ErrorType::ResourceNotFound)
        .title("Not found")
        .detail("urn:ngsi-ld:Vehicle:A4567")
        .build();
    for (endpoint, _) in json_ld_endpoints() {
        // The answer owns its problem, and the comparison keeps the problem scripted.
        let (request, response) = exchanged_on(endpoint, &retrieve, Answer::problem(details.clone()));
        assert_eq!(response.headers().typed_get::<ContentType>(), Some(ContentType::NgsiLd(NgsiLdMediaType::Json)));
        assert!(!response.headers().contains_key(LINK));
        assert_eq!(str::from_utf8(response.body()).unwrap(), details.render().to_string());
        let error = retrieve.decode(&ResponseContext::new(&request), response).unwrap_err();
        assert!(matches!(error, ResponseError::Problem { status: StatusCode::NOT_FOUND, details: read, .. } if *read == details));
    }
}

#[test]
fn a_multi_status_asked_for_in_json_ld_stays_json_without_a_context() {
    let id = vehicle_id();
    let delete = DeleteEntity::builder().id(&id).build();
    for (endpoint, _) in json_ld_endpoints() {
        let (request, response) = exchanged_on(endpoint, &delete, Answer::outcome(BatchOutcome::Partial(refused())));
        assert_eq!(response.status(), StatusCode::MULTI_STATUS);
        assert_eq!(response.headers().typed_get::<ContentType>(), Some(ContentType::NgsiLd(NgsiLdMediaType::Json)));
        assert!(!response.headers().contains_key(LINK));
        assert_eq!(str::from_utf8(response.body()).unwrap(), refused().render().to_string());
        let read = delete.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read, BatchOutcome::Partial(refused()));
    }
}

#[tokio::test]
async fn a_client_asking_for_json_ld_reads_the_page_and_the_subscription_with_the_context_of_their_bodies() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let id = subscription_id();
    let retrieve = RetrieveSubscription::builder().id(&id).kind(EntitySubscription).build();
    let script = Script::builder()
        .endpoint(endpoint_accepting(Accept::new(NgsiLdMediaType::JsonLd), Some(CONTEXT)))
        .expectation(Expectation::of(&query).answer(Answer::outcome(fast_vehicles(2))))
        .expectation(Expectation::of(&retrieve).answer(Answer::outcome(returned_subscription())))
        .build()
        .unwrap();
    let client = Client::builder()
        .base_url(Url::parse(ROOT).unwrap())
        .context(IriRefBuf::new(CONTEXT.to_owned()).unwrap())
        .accept(Accept::new(NgsiLdMediaType::JsonLd))
        .transport(&script)
        .build()
        .unwrap();
    let page = client.entities().query().entity_type("Vehicle").send().await.unwrap();
    let expected = [
        vehicle_with_context("urn:ngsi-ld:Vehicle:A4567", 80, CONTEXT),
        vehicle_with_context("urn:ngsi-ld:Vehicle:B9211", 95, CONTEXT),
    ];
    assert_eq!(page.items(), expected.as_slice());
    assert_eq!(page.total(), Some(2));
    let subscription = client.subscriptions().retrieve(&id).send().await.unwrap();
    let scripted = returned_subscription::<EntitySubscription>().render().to_string();
    let text = format!(r#"{},"@context":"{CONTEXT}"}}"#, scripted.strip_suffix('}').unwrap());
    assert_eq!(subscription, Subscription::<Output, EntitySubscription>::parse(&text).unwrap());
    script.verify().unwrap();
}
