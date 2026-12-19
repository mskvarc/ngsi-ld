use crate::{
    answering::exchanged_on,
    documents::{simplified_vehicle_feature, user_context, vehicle_feature, vehicle_feature_with_context_in_properties, vehicle_feature_with_own_context},
    fixtures::{ROOT, vehicle_id, vehicles},
};
use bytes::Bytes;
use headers::HeaderMapExt;
use http::{Response, header::LINK};
use iri_rs::IriRefBuf;
use ngsi_ld::{
    http::{
        ApiEndpoint,
        Page,
        ResponseContext,
        Retrieved,
        headers::{Accept, ContentType, GeoJsonBody, Link, Prefer},
        operation::{GeoJson, Operation, QueryEntities, RetrieveEntity, Simplified},
    },
    model::{CORE_CONTEXT, Context, Entity, Feature, FeatureCollection, Lossless, NgsiLdMediaType, Output},
    scripted::{Answer, Expectation, Script},
};
use pretty_assertions::assert_eq;
use url::Url;

/// The URL of the `@context` of the client.
const CONTEXT: &str = "https://example.org/context.jsonld";

/// The id of the first vehicle of a page.
const A: &str = "urn:ngsi-ld:Vehicle:A4567";
/// The id of the second vehicle of a page.
const B: &str = "urn:ngsi-ld:Vehicle:B9211";

/// The `GeoJSON` representation the operations ask for, with normalized entities.
const NORMALIZED: GeoJson<'static, Lossless> = GeoJson {
    form: Lossless::Normalized,
    geometry_property: None,
};

/// The `@context`s the endpoints name: none, so that their requests name the core context, and the one of the client.
const CONTEXTS: [Option<&str>; 2] = [None, Some(CONTEXT)];

/// The preferences that ask for the `@context` of a `GeoJSON` body in the body: none, and `body=ld+json`.
const IN_BODY: [Option<GeoJsonBody>; 2] = [None, Some(GeoJsonBody::LdJson)];

/// Every preference for the `@context` of a `GeoJSON` body.
const PREFERENCES: [Option<GeoJsonBody>; 3] = [None, Some(GeoJsonBody::LdJson), Some(GeoJsonBody::Json)];

/// The endpoint naming `context` as the `@context` of the client and stating `prefer` for the `@context` of a
/// `GeoJSON` body.
fn endpoint(context: Option<&str>, prefer: Option<GeoJsonBody>) -> ApiEndpoint {
    ApiEndpoint::builder()
        .base_url(Url::parse(ROOT).unwrap())
        .maybe_context(context.map(|url| IriRefBuf::new(url.to_owned()).unwrap()))
        .maybe_prefer(prefer.map(|body| Prefer::builder().geo_json_body(body).build().unwrap()))
        .build()
        .unwrap()
}

/// The URL of the `@context` the requests of an endpoint naming `context` carry: the core context when it names none.
fn requested(context: Option<&'static str>) -> &'static str {
    context.unwrap_or(CORE_CONTEXT.as_str())
}

/// The `@context` that is the reference `url`.
fn reference(url: &str) -> Context {
    Context::from(IriRefBuf::new(url.to_owned()).unwrap())
}

/// The context link naming `url`.
fn context_link(url: &str) -> Link {
    Link::try_json_ld_context(IriRefBuf::new(url.to_owned()).unwrap()).unwrap()
}

/// The Features of a page.
fn features() -> Vec<Feature<Entity<Output>>> {
    vec![vehicle_feature(A, 80), vehicle_feature(B, 95)]
}

/// Asserts that `response` is `application/geo+json`, and returns its body as text.
fn geo_json_body(response: &Response<Bytes>) -> &str {
    assert_eq!(
        response.headers().typed_get::<ContentType>(),
        Some(ContentType::NgsiLd(NgsiLdMediaType::GeoJson))
    );
    str::from_utf8(response.body()).unwrap()
}

#[test]
fn a_feature_collection_without_a_context_carries_the_context_of_the_request_as_its_last_member() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(NORMALIZED).build();
    for prefer in IN_BODY {
        for context in CONTEXTS {
            let page = Page::builder().items(features()).total(2).build();
            let (request, response) = exchanged_on(endpoint(context, prefer), &query, Answer::outcome(page));
            assert!(!response.headers().contains_key(LINK));
            let mut expected = FeatureCollection::new(features());
            expected.context = Some(reference(requested(context)));
            assert_eq!(geo_json_body(&response), expected.render(Lossless::Normalized).to_string());
            let read = query.decode(&ResponseContext::new(&request), response).unwrap();
            assert_eq!(read.items(), features().as_slice());
            assert_eq!(read.context(), Some(&reference(requested(context))));
            assert_eq!(read.total(), Some(2));
        }
    }
}

#[test]
fn a_feature_collection_without_a_context_preferring_body_json_carries_the_context_in_a_link() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(NORMALIZED).build();
    for context in CONTEXTS {
        let page = Page::builder().items(features()).build();
        let (request, response) = exchanged_on(endpoint(context, Some(GeoJsonBody::Json)), &query, Answer::outcome(page));
        let preferred = request.headers().typed_get::<Prefer>().and_then(|prefer| prefer.geo_json_body());
        assert_eq!(preferred, Some(GeoJsonBody::Json));
        assert_eq!(response.headers().typed_get::<Link>(), Some(context_link(requested(context))));
        assert_eq!(
            geo_json_body(&response),
            FeatureCollection::new(features()).render(Lossless::Normalized).to_string()
        );
        let read = query.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read.items(), features().as_slice());
        assert_eq!(read.context(), None);
    }
}

#[test]
fn a_feature_without_a_context_carries_the_context_of_the_request_as_its_last_member() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(NORMALIZED).build();
    for prefer in IN_BODY {
        for context in CONTEXTS {
            let answer = Answer::outcome(Retrieved::builder().body(vehicle_feature(id.as_str(), 80)).build());
            let (request, response) = exchanged_on(endpoint(context, prefer), &retrieve, answer);
            assert!(!response.headers().contains_key(LINK));
            let mut expected = vehicle_feature(id.as_str(), 80);
            expected.context = Some(reference(requested(context)));
            assert_eq!(geo_json_body(&response), expected.render(Lossless::Normalized).to_string());
            let read = retrieve.decode(&ResponseContext::new(&request), response).unwrap();
            assert_eq!(read.body(), &expected);
        }
    }
}

#[test]
fn a_feature_without_a_context_preferring_body_json_carries_the_context_in_a_link() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(NORMALIZED).build();
    for context in CONTEXTS {
        let answer = Answer::outcome(Retrieved::builder().body(vehicle_feature(id.as_str(), 80)).build());
        let (request, response) = exchanged_on(endpoint(context, Some(GeoJsonBody::Json)), &retrieve, answer);
        assert_eq!(response.headers().typed_get::<Link>(), Some(context_link(requested(context))));
        assert_eq!(
            geo_json_body(&response),
            vehicle_feature(id.as_str(), 80).render(Lossless::Normalized).to_string()
        );
        let read = retrieve.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read.body(), &vehicle_feature(id.as_str(), 80));
    }
}

#[test]
fn a_page_of_simplified_features_carries_the_context_in_the_collection_or_in_a_link_as_the_request_prefers() {
    let vehicles = vehicles();
    let query = QueryEntities::builder()
        .entity_type(&vehicles)
        .format(GeoJson {
            form: Simplified,
            geometry_property: None,
        })
        .build();
    let features = || vec![simplified_vehicle_feature(A, 80), simplified_vehicle_feature(B, 95)];

    let page = Page::builder().items(features()).build();
    let (request, response) = exchanged_on(endpoint(Some(CONTEXT), None), &query, Answer::outcome(page));
    assert!(!response.headers().contains_key(LINK));
    let mut expected = FeatureCollection::new(features());
    expected.context = Some(reference(CONTEXT));
    assert_eq!(geo_json_body(&response), expected.render().to_string());
    let read = query.decode(&ResponseContext::new(&request), response).unwrap();
    assert_eq!(read.items(), features().as_slice());
    assert_eq!(read.context(), Some(&reference(CONTEXT)));

    let page = Page::builder().items(features()).build();
    let (request, response) = exchanged_on(endpoint(Some(CONTEXT), Some(GeoJsonBody::Json)), &query, Answer::outcome(page));
    assert_eq!(response.headers().typed_get::<Link>(), Some(context_link(CONTEXT)));
    assert_eq!(geo_json_body(&response), FeatureCollection::new(features()).render().to_string());
    let read = query.decode(&ResponseContext::new(&request), response).unwrap();
    assert_eq!(read.items(), features().as_slice());
    assert_eq!(read.context(), None);
}

#[test]
fn the_prefer_of_each_received_request_places_the_context_of_the_feature_answering_it() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(NORMALIZED).build();
    let answer = Answer::outcome(Retrieved::builder().body(vehicle_feature(id.as_str(), 80)).build());
    let script = Script::builder()
        .endpoint(endpoint(Some(CONTEXT), None))
        .expectation(Expectation::of(&retrieve).answer(answer))
        .build()
        .unwrap();
    let in_body = script.respond(&retrieve.to_request(&endpoint(Some(CONTEXT), None)).unwrap());
    let linked = script.respond(&retrieve.to_request(&endpoint(Some(CONTEXT), Some(GeoJsonBody::Json))).unwrap());
    script.verify().unwrap();
    let mut expected = vehicle_feature(id.as_str(), 80);
    assert_eq!(linked.headers().typed_get::<Link>(), Some(context_link(CONTEXT)));
    assert_eq!(geo_json_body(&linked), expected.render(Lossless::Normalized).to_string());
    expected.context = Some(reference(CONTEXT));
    assert!(!in_body.headers().contains_key(LINK));
    assert_eq!(geo_json_body(&in_body), expected.render(Lossless::Normalized).to_string());
}

#[test]
fn a_geo_json_body_is_placed_by_the_prefer_of_the_request_whatever_its_accept() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(NORMALIZED).build();
    for accept in [NgsiLdMediaType::Json, NgsiLdMediaType::JsonLd] {
        let answered = |prefer| {
            let accepting = endpoint(Some(CONTEXT), prefer).with_accept(Accept::new(accept));
            let answer = Answer::outcome(Retrieved::builder().body(vehicle_feature(id.as_str(), 80)).build());
            exchanged_on(accepting, &retrieve, answer).1
        };
        let in_body = answered(None);
        assert!(!in_body.headers().contains_key(LINK));
        let mut expected = vehicle_feature(id.as_str(), 80);
        expected.context = Some(reference(CONTEXT));
        assert_eq!(geo_json_body(&in_body), expected.render(Lossless::Normalized).to_string());
        let linked = answered(Some(GeoJsonBody::Json));
        assert_eq!(linked.headers().typed_get::<Link>(), Some(context_link(CONTEXT)));
        assert_eq!(
            geo_json_body(&linked),
            vehicle_feature(id.as_str(), 80).render(Lossless::Normalized).to_string()
        );
    }
}

#[test]
fn a_feature_collection_carrying_its_context_keeps_it_with_no_context_link_whatever_the_request_prefers() {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(NORMALIZED).build();
    for prefer in PREFERENCES {
        let page = Page::builder().items(features()).context(user_context()).build();
        let (request, response) = exchanged_on(endpoint(None, prefer), &query, Answer::outcome(page));
        assert!(!response.headers().contains_key(LINK));
        let mut expected = FeatureCollection::new(features());
        expected.context = Some(user_context());
        assert_eq!(geo_json_body(&response), expected.render(Lossless::Normalized).to_string());
        let read = query.decode(&ResponseContext::new(&request), response).unwrap();
        assert_eq!(read.items(), features().as_slice());
        assert_eq!(read.context(), Some(&user_context()));
    }
}

#[test]
fn a_feature_carrying_its_context_beside_its_members_or_in_its_properties_keeps_it_with_no_context_link() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(NORMALIZED).build();
    for carrying in [vehicle_feature_with_own_context, vehicle_feature_with_context_in_properties] {
        for prefer in PREFERENCES {
            let answer = Answer::outcome(Retrieved::builder().body(carrying(id.as_str(), 80)).build());
            let (request, response) = exchanged_on(endpoint(None, prefer), &retrieve, answer);
            assert!(!response.headers().contains_key(LINK));
            assert_eq!(geo_json_body(&response), carrying(id.as_str(), 80).render(Lossless::Normalized).to_string());
            let read = retrieve.decode(&ResponseContext::new(&request), response).unwrap();
            assert_eq!(read.body(), &carrying(id.as_str(), 80));
        }
    }
}
