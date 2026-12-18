use crate::{
    answering::exchanged_on,
    documents::vehicle_feature,
    fixtures::{ROOT, returned_vehicle, vehicle_id, vehicles},
};
use bytes::Bytes;
use headers::HeaderMapExt;
use http::{HeaderValue, Response, header::LINK};
use iri_rs::IriRefBuf;
use ngsi_ld::{
    http::{
        ContextDelivery,
        Endpoint,
        Page,
        ResponseContext,
        Retrieved,
        headers::{Accept, ContentType, GeoJsonBody, Link, LinkValue, Prefer, RelationType},
        operation::{GeoJson, Operation, QueryEntities, QueryMethod, RetrieveEntity},
    },
    model::{CORE_CONTEXT, Context, ContextEntry, Entity, FeatureCollection, InlineContext, Lossless, NgsiLdMediaType, Output, RawJson, Representation},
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

/// The endpoint asking for `accept` and naming `context` as the `@context` of the client, which a request with a body
/// carries in it, as `application/ld+json`.
fn json_ld_body_endpoint(accept: NgsiLdMediaType, context: Context) -> Endpoint {
    Endpoint::builder()
        .base_url(Url::parse(ROOT).unwrap())
        .context(context)
        .context_delivery(ContextDelivery::LdJsonBody)
        .accept(Accept::new(accept))
        .build()
        .unwrap()
}

/// The `@context` that is the reference `url`.
fn reference(url: &str) -> Context {
    Context::from(IriRefBuf::new(url.to_owned()).unwrap())
}

/// The context link naming `url`.
fn context_link(url: &str) -> Link {
    Link::try_json_ld_context(IriRefBuf::new(url.to_owned()).unwrap()).unwrap()
}

/// The `@context`s no `Link` can name: an inline context, and an array of one reference.
fn unlinkable_contexts() -> [Context; 2] {
    let inline: InlineContext = r#"{"speed":"https://example.org/speed"}"#.parse().unwrap();
    [
        Context::from(ContextEntry::from(inline)),
        Context::from(vec![ContextEntry::from(IriRefBuf::new(CONTEXT.to_owned()).unwrap())]),
    ]
}

/// The two vehicles of a page, with `context` as their `@context`.
fn vehicles_with_context(context: Option<&Context>) -> [Entity<Output>; 2] {
    [returned_vehicle(A, 80), returned_vehicle(B, 95)].map(|mut vehicle| {
        // Each vehicle owns its `@context`.
        vehicle.context = context.cloned();
        vehicle
    })
}

/// The JSON array of `vehicles` in normalized representation.
fn rendered(vehicles: &[Entity<Output>]) -> String {
    RawJson::array(vehicles.iter().map(|vehicle| vehicle.render(Representation::Normalized))).to_string()
}

/// The `Content-Type` of `response`.
fn content_type(response: &Response<Bytes>) -> Option<ContentType> {
    response.headers().typed_get::<ContentType>()
}

/// The body of `response`, as text.
fn body(response: &Response<Bytes>) -> &str {
    str::from_utf8(response.body()).unwrap()
}

#[test]
fn a_post_query_naming_its_context_in_a_json_ld_body_is_answered_with_that_context_in_a_link_or_in_each_entity() {
    let vehicles = vehicles();
    let query = QueryEntities::builder()
        .entity_type(&vehicles)
        .format(Lossless::Normalized)
        .method(QueryMethod::Post)
        .build();
    let answered = |accept| {
        let page = Page::builder().items(vehicles_with_context(None)).build();
        exchanged_on(json_ld_body_endpoint(accept, reference(CONTEXT)), &query, Answer::outcome(page))
    };

    let (request, response) = answered(NgsiLdMediaType::Json);
    assert_eq!(request.headers().typed_get::<ContentType>(), Some(ContentType::NgsiLd(NgsiLdMediaType::JsonLd)));
    assert!(!request.headers().contains_key(LINK));
    assert_eq!(content_type(&response), Some(ContentType::NgsiLd(NgsiLdMediaType::Json)));
    assert_eq!(response.headers().typed_get::<Link>(), Some(context_link(CONTEXT)));
    assert_eq!(body(&response), rendered(&vehicles_with_context(None)));
    let read = query.decode(&ResponseContext::new(&request), response).unwrap();
    assert_eq!(read.items(), vehicles_with_context(None).as_slice());

    let (request, response) = answered(NgsiLdMediaType::JsonLd);
    assert!(!request.headers().contains_key(LINK));
    assert_eq!(content_type(&response), Some(ContentType::NgsiLd(NgsiLdMediaType::JsonLd)));
    assert!(!response.headers().contains_key(LINK));
    let expected = vehicles_with_context(Some(&reference(CONTEXT)));
    assert_eq!(body(&response), rendered(&expected));
    let read = query.decode(&ResponseContext::new(&request), response).unwrap();
    assert_eq!(read.items(), expected.as_slice());
}

#[test]
fn a_context_no_link_can_name_is_answered_in_each_entity_whatever_the_request_accepts() {
    let vehicles = vehicles();
    let query = QueryEntities::builder()
        .entity_type(&vehicles)
        .format(Lossless::Normalized)
        .method(QueryMethod::Post)
        .build();
    for context in unlinkable_contexts() {
        for accept in [NgsiLdMediaType::Json, NgsiLdMediaType::JsonLd] {
            // The endpoint owns its context, and the comparison keeps the context sent.
            let endpoint = json_ld_body_endpoint(accept, context.clone());
            let page = Page::builder().items(vehicles_with_context(None)).build();
            let (request, response) = exchanged_on(endpoint, &query, Answer::outcome(page));
            assert_eq!(content_type(&response), Some(ContentType::NgsiLd(NgsiLdMediaType::JsonLd)));
            assert!(!response.headers().contains_key(LINK));
            let expected = vehicles_with_context(Some(&context));
            assert_eq!(body(&response), rendered(&expected));
            let read = query.decode(&ResponseContext::new(&request), response).unwrap();
            assert_eq!(read.items(), expected.as_slice());
        }
    }
}

#[test]
fn an_empty_page_whose_request_context_no_link_can_name_carries_no_context() {
    let vehicles = vehicles();
    let query = QueryEntities::builder()
        .entity_type(&vehicles)
        .format(Lossless::Normalized)
        .method(QueryMethod::Post)
        .build();
    for context in unlinkable_contexts() {
        for accept in [NgsiLdMediaType::Json, NgsiLdMediaType::JsonLd] {
            // The endpoint owns its context, and the loop sends it again.
            let endpoint = json_ld_body_endpoint(accept, context.clone());
            let page = Page::builder().items(Vec::<Entity<Output>>::new()).build();
            let (request, response) = exchanged_on(endpoint, &query, Answer::outcome(page));
            assert_eq!(content_type(&response), Some(ContentType::NgsiLd(NgsiLdMediaType::Json)));
            assert!(!response.headers().contains_key(LINK));
            assert_eq!(body(&response), "[]");
            let read = query.decode(&ResponseContext::new(&request), response).unwrap();
            assert_eq!(read.items(), []);
        }
    }
}

#[test]
fn a_feature_collection_whose_request_context_no_link_can_name_carries_it_as_its_last_member_whatever_the_request_prefers() {
    let vehicles = vehicles();
    let query = QueryEntities::builder()
        .entity_type(&vehicles)
        .format(GeoJson {
            form: Lossless::Normalized,
            geometry_property: None,
        })
        .method(QueryMethod::Post)
        .build();
    for context in unlinkable_contexts() {
        for prefer in [None, Some(GeoJsonBody::LdJson), Some(GeoJsonBody::Json)] {
            // The endpoint owns its context, and the comparison keeps the context sent.
            let unpreferring = json_ld_body_endpoint(NgsiLdMediaType::GeoJson, context.clone());
            let endpoint = match prefer {
                Some(body) => unpreferring.with_prefer(Prefer::builder().geo_json_body(body).build().unwrap()),
                None => unpreferring,
            };
            let page = Page::builder().items([vehicle_feature(A, 80)]).build();
            let (request, response) = exchanged_on(endpoint, &query, Answer::outcome(page));
            assert_eq!(content_type(&response), Some(ContentType::NgsiLd(NgsiLdMediaType::GeoJson)));
            assert!(!response.headers().contains_key(LINK));
            let mut expected = FeatureCollection::new(vec![vehicle_feature(A, 80)]);
            // The collection owns its context, and the comparison keeps the context sent.
            expected.context = Some(context.clone());
            assert_eq!(body(&response), expected.render(Lossless::Normalized).to_string());
            let read = query.decode(&ResponseContext::new(&request), response).unwrap();
            assert_eq!(read.items(), [vehicle_feature(A, 80)].as_slice());
            assert_eq!(read.context(), Some(&context));
        }
    }
}

/// The further `Link` of an endpoint: a profile link.
fn profile_link() -> Link {
    let profile = LinkValue::builder(IriRefBuf::new("https://uri.etsi.org/ngsi-ld/profile/version".to_owned()).unwrap())
        .rel(RelationType::Profile)
        .build();
    Link::try_new(profile).unwrap()
}

#[test]
fn a_request_with_a_profile_link_is_answered_with_a_link_naming_its_context_alone() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    for (context, named) in [(None, CORE_CONTEXT.as_str()), (Some(reference(CONTEXT)), CONTEXT)] {
        let endpoint = Endpoint::builder()
            .base_url(Url::parse(ROOT).unwrap())
            .maybe_context(context)
            .build()
            .unwrap()
            .with_link(profile_link())
            .unwrap();
        let answer = Answer::outcome(Retrieved::builder().body(returned_vehicle(id.as_str(), 80)).build());
        let (request, response) = exchanged_on(endpoint, &retrieve, answer);
        let sent = request.headers().typed_get::<Link>().unwrap();
        assert_eq!(sent.find_by_rel(&RelationType::Profile).count(), 1);
        let link = response.headers().typed_get::<Link>().unwrap();
        assert_eq!(link, context_link(named));
        assert_eq!(link.find_by_rel(&RelationType::Profile).count(), 0);
    }
}

#[test]
fn a_malformed_context_link_is_answered_as_no_link_in_either_placement() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let answered = |accept| {
        let answer = Answer::outcome(Retrieved::builder().body(returned_vehicle(id.as_str(), 80)).build());
        let script = Script::builder()
            .endpoint(
                Endpoint::builder()
                    .base_url(Url::parse(ROOT).unwrap())
                    .accept(Accept::new(accept))
                    .build()
                    .unwrap(),
            )
            .expectation(Expectation::of(&retrieve).answer(answer))
            .build()
            .unwrap();
        let unlinked = retrieve.to_request(script.endpoint()).unwrap();
        let mut malformed = retrieve.to_request(script.endpoint()).unwrap();
        malformed.headers_mut().append(
            LINK,
            HeaderValue::from_static(r#"https://example.org/context.jsonld; rel="http://www.w3.org/ns/json-ld#context""#),
        );
        let to_malformed = script.respond(&malformed);
        let to_unlinked = script.respond(&unlinked);
        script.verify().unwrap();
        assert_eq!(to_malformed.headers(), to_unlinked.headers());
        assert_eq!(to_malformed.body(), to_unlinked.body());
        to_malformed
    };

    let linked = answered(NgsiLdMediaType::Json);
    assert_eq!(content_type(&linked), Some(ContentType::NgsiLd(NgsiLdMediaType::Json)));
    assert_eq!(linked.headers().typed_get::<Link>(), Some(context_link(CORE_CONTEXT.as_str())));
    assert_eq!(body(&linked), returned_vehicle(id.as_str(), 80).render(Representation::Normalized).to_string());

    let embedded = answered(NgsiLdMediaType::JsonLd);
    assert_eq!(content_type(&embedded), Some(ContentType::NgsiLd(NgsiLdMediaType::JsonLd)));
    assert!(!embedded.headers().contains_key(LINK));
    let mut expected = returned_vehicle(id.as_str(), 80);
    expected.context = Some(reference(CORE_CONTEXT.as_str()));
    assert_eq!(body(&embedded), expected.render(Representation::Normalized).to_string());
}
