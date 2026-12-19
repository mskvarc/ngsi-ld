//! The scripts of the `scripted` namespace: how a script matches requests, counts calls and answers, read back by the
//! operations and by a client sending through it; and the remote contexts it serves. Everything runs in memory, with
//! no socket.

/// The endpoint, the operations' inputs and the outcomes the tests script.
mod fixtures {
    use iri_rs::{IriRefBuf, iri};
    use ngsi_ld::{
        http::{
            ApiEndpoint,
            BatchEntityError,
            BatchOperationResult,
            Page,
            headers::{ContentRange, ContentRangeSize, GeoJsonBody, NgsiLdEntityMap, OptionalHeader, Prefer},
        },
        model::{AttributeName, ContextId, Entity, EntityId, ErrorType, Input, Lossless, Output, ProblemDetails},
        query::{SelectorType, q::Query},
        registration::{EntityMapId, RegistrationId},
        snapshot::SnapshotId,
        subscription::SubscriptionId,
    };
    use std::num::NonZeroU64;
    use url::Url;

    /// The API root the scripts answer under and the clients send to.
    pub(crate) const ROOT: &str = "http://broker.test/ngsi-ld/v1/";

    /// The endpoint the scripts answer as, on the default tenant.
    pub(crate) fn endpoint() -> ApiEndpoint {
        ApiEndpoint::builder().base_url(Url::parse(ROOT).unwrap()).build().unwrap()
    }

    /// The endpoint the scripts answer as, on the default tenant, preferring `body=json`: the `@context` of a
    /// `GeoJSON` body in a `Link` (clause 6.3.6).
    pub(crate) fn body_json_endpoint() -> ApiEndpoint {
        ApiEndpoint::builder()
            .base_url(Url::parse(ROOT).unwrap())
            .prefer(Prefer::builder().geo_json_body(GeoJsonBody::Json).build().unwrap())
            .build()
            .unwrap()
    }

    /// The entity type the queries select.
    pub(crate) fn vehicles() -> SelectorType {
        "Vehicle".parse().unwrap()
    }

    /// A query `q` of the given text.
    pub(crate) fn query(text: &str) -> Query {
        text.parse().unwrap()
    }

    /// The id of the vehicle the tests create, change and delete.
    pub(crate) fn vehicle_id() -> EntityId {
        iri!("urn:ngsi-ld:Vehicle:A4567").into()
    }

    /// A vehicle as a client sends it.
    pub(crate) fn vehicle() -> Entity<Input> {
        Entity::builder().id(vehicle_id()).entity_type("Vehicle").property("speed", 80).build().unwrap()
    }

    /// A vehicle as a broker returns it.
    pub(crate) fn returned_vehicle(id: &str, speed: u32) -> Entity<Output> {
        let text = format!(r#"{{"id":"{id}","type":"Vehicle","speed":{{"type":"Property","value":{speed}}}}}"#);
        Entity::<Output>::parse(&text, Lossless::Normalized).unwrap()
    }

    /// A page of two fast vehicles, out of `total`.
    pub(crate) fn fast_vehicles(total: u64) -> Page<Entity<Output>> {
        Page::builder()
            .items([
                returned_vehicle("urn:ngsi-ld:Vehicle:A4567", 80),
                returned_vehicle("urn:ngsi-ld:Vehicle:B9211", 95),
            ])
            .total(total)
            .build()
    }

    /// The result of an operation on two vehicles that a registered context source refused for one of them.
    pub(crate) fn refused() -> BatchOperationResult {
        BatchOperationResult {
            success: vec![iri!("urn:ngsi-ld:Vehicle:B9211").into()],
            errors: vec![BatchEntityError {
                entity_id: vehicle_id(),
                error: ProblemDetails::builder()
                    .error_type(ErrorType::InternalError)
                    .title("Internal error")
                    .detail("the context source is unavailable")
                    .build(),
                registration_id: Some("urn:ngsi-ld:ContextSourceRegistration:r1".parse().unwrap()),
            }],
        }
    }

    /// The `Location` of a created resource at `path`, as an outcome holds it.
    pub(crate) fn location(path: &str) -> OptionalHeader<IriRefBuf> {
        OptionalHeader::Valid(IriRefBuf::new(path.to_owned()).unwrap())
    }

    /// The attribute the attribute operations address.
    pub(crate) fn speed() -> AttributeName {
        "speed".parse().unwrap()
    }

    /// The id of the subscription the subscription operations address.
    pub(crate) fn subscription_id() -> SubscriptionId {
        "urn:ngsi-ld:Subscription:1".parse().unwrap()
    }

    /// The id of the registration the registration operations address.
    pub(crate) fn registration_id() -> RegistrationId {
        "urn:ngsi-ld:ContextSourceRegistration:csr1".parse().unwrap()
    }

    /// The id of the stored `@context` the stored context operations address.
    pub(crate) fn context_id() -> ContextId {
        "urn:ngsi-ld:context:c1".parse().unwrap()
    }

    /// The id of the snapshot the snapshot operations address.
    pub(crate) fn snapshot_id() -> SnapshotId {
        "urn:ngsi-ld:Snapshot:1".parse().unwrap()
    }

    /// The id of the entity map the entity map operations address.
    pub(crate) fn entity_map_id() -> EntityMapId {
        "urn:ngsi-ld:EntityMap:1".parse().unwrap()
    }

    /// The location of the entity map a broker used, as `NGSILD-EntityMap` names it.
    pub(crate) fn entity_map_location() -> NgsiLdEntityMap {
        NgsiLdEntityMap::try_new(IriRefBuf::new("/ngsi-ld/v1/entityMaps/urn:ngsi-ld:EntityMap:1".to_owned()).unwrap()).unwrap()
    }

    /// The part of the requested time range a partial temporal answer covers: five instances back from its end.
    pub(crate) fn covered() -> ContentRange {
        ContentRange::try_new(
            "2018-08-01T12:07:00Z".parse().unwrap(),
            "2018-08-01T12:03:00Z".parse().unwrap(),
            ContentRangeSize::LastN(NonZeroU64::new(5).unwrap()),
        )
        .unwrap()
    }
}

/// Answers an operation with a script and reads the answer back with the operation.
mod answering {
    use crate::fixtures::endpoint;
    use bytes::Bytes;
    use http::{Request, Response};
    use ngsi_ld::{
        http::{ApiEndpoint, ResponseContext, ResponseError},
        scripted::{Answer, Answerable, Expectation, Script},
    };
    use pretty_assertions::assert_eq;
    use std::fmt::Debug;

    /// The request `operation` builds for a script on `endpoint` that answers it with `answer`, and the response of the
    /// script. The script is verified: the request matched its expectation.
    pub(crate) fn exchanged_on<O: Answerable>(endpoint: ApiEndpoint, operation: &O, answer: Answer<O::Outcome>) -> (Request<Bytes>, Response<Bytes>) {
        let script = Script::builder()
            .endpoint(endpoint)
            .expectation(Expectation::of(operation).answer(answer))
            .build()
            .unwrap();
        let request = operation.to_request(script.endpoint()).unwrap();
        let response = script.respond(&request);
        script.verify().unwrap();
        (request, response)
    }

    /// What `operation` reads from the answer to its own request of a script on `endpoint` that answers it with
    /// `answer`. The script is verified: the request matched its expectation.
    pub(crate) fn answered_on<O: Answerable>(endpoint: ApiEndpoint, operation: &O, answer: Answer<O::Outcome>) -> Result<O::Outcome, ResponseError> {
        let (request, response) = exchanged_on(endpoint, operation, answer);
        operation.decode(&ResponseContext::new(&request), response)
    }

    /// What `operation` reads from the answer `answer` of a script on the default endpoint.
    pub(crate) fn answered<O: Answerable>(operation: &O, answer: Answer<O::Outcome>) -> Result<O::Outcome, ResponseError> {
        answered_on(endpoint(), operation, answer)
    }

    /// Asserts that `operation` reads `outcome` back, equal, from the answer a script on `endpoint` writes for it.
    pub(crate) fn assert_reads_back_on<O: Answerable<Outcome: Clone + Debug + PartialEq>>(endpoint: ApiEndpoint, operation: &O, outcome: &O::Outcome) {
        // The script owns the answer it writes, and the comparison keeps the outcome scripted.
        assert_eq!(&answered_on(endpoint, operation, Answer::outcome(outcome.clone())).unwrap(), outcome);
    }

    /// Asserts that `operation` reads `outcome` back, equal, from the answer a script on the default endpoint writes for
    /// it.
    pub(crate) fn assert_reads_back<O: Answerable<Outcome: Clone + Debug + PartialEq>>(operation: &O, outcome: &O::Outcome) {
        assert_reads_back_on(endpoint(), operation, outcome);
    }
}

/// Writes one test per operation of a table. Each test binds the inputs its operation borrows, builds the operation,
/// and asserts that every outcome of the table is read back equal from the answer a script writes for it.
macro_rules! reads_back {
    (
        outcomes: $outcomes:expr;
        $($test:ident { $(let $input:pat = $value:expr;)* $operation:expr })+
    ) => {
        $(
            #[test]
            fn $test() {
                $(let $input = $value;)*
                let operation = $operation;
                for outcome in $outcomes {
                    crate::answering::assert_reads_back(&operation, &outcome);
                }
            }
        )+
    };
}

/// The documents a broker returns, shared by the tests of several kinds of answer.
#[path = "scripted/documents.rs"]
mod documents;

/// The context source registration a registration test sends.
#[path = "support/context_sources.rs"]
mod context_sources;

/// The answers of the operations that create, change and delete: what each kind of write outcome reads back as.
#[path = "scripted/answers_writes.rs"]
mod answers_writes;

/// The answers of queries: pages of entities, of temporal evolutions, of subscriptions and of registrations.
#[path = "scripted/answers_pages.rs"]
mod answers_pages;

/// The answers of retrievals: an entity in each representation, a temporal evolution, an attribute, its value, and a
/// created entity map.
#[path = "scripted/answers_retrievals.rs"]
mod answers_retrievals;

/// The answers of retrievals of one document other than an entity, and of lists of documents.
#[path = "scripted/answers_documents.rs"]
mod answers_documents;

/// The answers outside the outcomes of an operation, problems and unchecked answers, and the `Link` every answer
/// carries or omits.
#[path = "scripted/answers_problems.rs"]
mod answers_problems;

/// The answers to a request whose `Accept` prefers `application/ld+json`: the `@context` in each document instead of
/// a `Link`.
#[path = "scripted/answers_json_ld.rs"]
mod answers_json_ld;

/// The `@context` an answer carries: the one of the request it answers, read from its `application/ld+json` body or
/// its `Link`, in a `Link` naming it alone or in the body.
#[path = "scripted/answers_contexts.rs"]
mod answers_contexts;

/// The answers in the `GeoJSON` representation: the `@context` of the request as the last member of a Feature or a
/// `FeatureCollection`, or in a `Link` when the request prefers `body=json`, and none beside a body carrying its own.
#[path = "scripted/answers_geo_json.rs"]
mod answers_geo_json;

/// How a received request is matched against the request of an expectation.
#[path = "scripted/matching.rs"]
mod matching;

/// How a received body is matched: the members its binding implies, and a geoquery in either spelling of its
/// coordinates.
#[path = "scripted/matching_bodies.rs"]
mod matching_bodies;

/// How the calls of an expectation are counted and answered in turn.
#[path = "scripted/calls.rs"]
mod calls;

/// The requests a script keeps, as it received them.
#[path = "scripted/received.rs"]
mod received;

/// A client sending through a script.
#[path = "scripted/transport.rs"]
mod transport;

/// A client reading the answers of a script under the active context of its `@context`.
#[cfg(feature = "linked-data")]
#[path = "scripted/user_contexts.rs"]
mod user_contexts;

/// Remote contexts: the context documents they serve at paths below a base URL, the answers they give in turn, and
/// the downloads they count.
#[path = "scripted/remote_contexts.rs"]
mod remote_contexts;

/// A client loading remote contexts through remote contexts as its transport.
#[cfg(feature = "linked-data")]
#[path = "scripted/context_loading.rs"]
mod context_loading;

/// The scripts a builder refuses.
#[path = "scripted/building.rs"]
mod building;
