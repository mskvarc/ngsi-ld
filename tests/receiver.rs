//! Notifications received by `receiver::Listener` over HTTP (clause 6.3.8): each kind of notification is read and
//! yielded with the request that carried it, a listener takes over a socket already bound, answers with the replies it
//! is given, refuses a request that is not a notification, and stops once its notifications are dropped or its serving
//! task is aborted.

use headers::Header;
use http::{
    HeaderName,
    Method,
    Request,
    Response,
    StatusCode,
    Version,
    header::{ALLOW, CONTENT_TYPE, LINK},
};
use ngsi_ld::{
    http::{DeliveryError, headers::NgsiLdTenant},
    model::{DocumentError, Entity, ErrorType, FeatureCollection, Lossless, MemberError, Output, ProblemDetails, Projected, SimplifiedEntity},
    receiver::{Listener, ListenerError, Notifications, ReceiveError, Reply, Serving},
    registration::CSourceNotification,
    snapshot::SnapshotNotification,
    subscription::{Notification, ReadErrorKind},
};
use pretty_assertions::assert_eq;
use std::{
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener},
    num::NonZeroUsize,
    time::{Duration, Instant},
};
use tokio::{
    task::{self, JoinHandle},
    time::{sleep, timeout},
};
use ureq::Agent;
use url::Url;

/// The address the listeners bind: the loopback interface, on a port the system chooses.
const LOOPBACK: SocketAddr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0));

/// A notification of one vehicle, in the normalized representation.
const NORMALIZED: &str = r#"{"id":"urn:ngsi-ld:Notification:1","type":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":[{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle","speed":{"type":"Property","value":80}}]}"#;

/// A notification of one vehicle, in the simplified representation.
const SIMPLIFIED: &str = r#"{"id":"urn:ngsi-ld:Notification:1","type":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":[{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle","speed":80}]}"#;

/// A notification of one vehicle whose `pick` kept only its speed, in the normalized representation.
const PROJECTED: &str = r#"{"id":"urn:ngsi-ld:Notification:1","type":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":[{"speed":{"type":"Property","value":80}}]}"#;

/// A notification of one vehicle whose `pick` kept only its speed, in the simplified representation.
const PROJECTED_SIMPLIFIED: &str = r#"{"id":"urn:ngsi-ld:Notification:1","type":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":[{"speed":80}]}"#;

/// A notification of one vehicle as a `GeoJSON` `FeatureCollection`, in the normalized representation.
const GEO_JSON: &str = r#"{"id":"urn:ngsi-ld:Notification:1","type":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":{"type":"FeatureCollection","features":[{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Feature","geometry":{"type":"Point","coordinates":[8,40]},"properties":{"type":"Vehicle","location":{"type":"GeoProperty","value":{"type":"Point","coordinates":[8,40]}}}}],"@context":"https://example.org/context.jsonld"}}"#;

/// A notification of one vehicle as a `GeoJSON` `FeatureCollection`, in the simplified representation.
const GEO_JSON_SIMPLIFIED: &str = r#"{"id":"urn:ngsi-ld:Notification:1","type":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":{"type":"FeatureCollection","features":[{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Feature","geometry":{"type":"Point","coordinates":[8,40]},"properties":{"type":"Vehicle","location":{"type":"Point","coordinates":[8,40]}}}]}}"#;

/// A context source notification of one registration.
const REGISTRATIONS: &str = r#"{"id":"urn:ngsi-ld:Notification:2","type":"ContextSourceNotification","subscriptionId":"urn:ngsi-ld:Subscription:registrations","notifiedAt":"2024-05-01T10:00:00Z","triggerReason":"newlyMatching","data":[{"id":"urn:ngsi-ld:ContextSourceRegistration:csr1","type":"ContextSourceRegistration","information":[{"entities":[{"type":"Vehicle"}]}],"endpoint":"http://my.csource.org:1026/"}]}"#;

/// A snapshot notification of a snapshot whose one query succeeded.
const SNAPSHOT: &str = r#"{"id":"urn:ngsi-ld:Notification:3","type":"SnapshotNotification","expiresAt":"2030-01-01T00:00:00Z","notifiedAt":"2024-05-01T10:05:00Z","snapshotId":"urn:ngsi-ld:Snapshot:1","snapshotPriority":5,"snapshotQueriesDetails":[{"resultStatus":"success"}],"snapshotStatus":"success"}"#;

/// The `Link` header naming the user context of a notification with an `application/json` body.
const CONTEXT_LINK: &str = r#"<https://example.org/context.jsonld>; rel="http://www.w3.org/ns/json-ld#context"; type="application/ld+json""#;

/// The header the subscription's `receiverInfo` asks for.
const AUTH_TOKEN: HeaderName = HeaderName::from_static("x-auth-token");

/// How long a test waits for what the listener yields or for it to stop.
const PATIENCE: Duration = Duration::from_secs(5);

/// The task serving a listener.
type ServingTask = JoinHandle<Result<(), ListenerError>>;

/// Binds a listener on the loopback interface, reads its notifications with `read`, serves it on a task of its own,
/// and returns its notification endpoint URI, the task and the notifications.
fn listen<N>(read: impl FnOnce(Listener) -> (Serving, Notifications<N>)) -> (Url, ServingTask, Notifications<N>) {
    serve_on(Listener::bind(LOOPBACK).unwrap(), read)
}

/// Reads the notifications of `listener` with `read`, serves it on a task of its own, and returns its notification
/// endpoint URI, the task and the notifications.
fn serve_on<N>(listener: Listener, read: impl FnOnce(Listener) -> (Serving, Notifications<N>)) -> (Url, ServingTask, Notifications<N>) {
    let url = listener.url().clone();
    let (serving, notifications) = read(listener);
    (url, tokio::spawn(serving), notifications)
}

/// A request of `method` to `url` with `headers` and `body`.
fn request(method: Method, url: &Url, headers: &[(&HeaderName, &str)], body: &str) -> Request<Vec<u8>> {
    let mut builder = Request::builder().method(method).uri(url.as_str());
    for &(name, value) in headers {
        builder = builder.header(name, value);
    }
    builder.body(body.as_bytes().to_vec()).unwrap()
}

/// A notification request to `url` of `body` as `application/json`, with `headers` besides.
fn notification(url: &Url, headers: &[(&HeaderName, &str)], body: &str) -> Request<Vec<u8>> {
    let mut all = vec![(&CONTENT_TYPE, "application/json")];
    all.extend_from_slice(headers);
    request(Method::POST, url, &all, body)
}

/// Sends `request` and returns the answer, whatever its status.
async fn send(request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    task::spawn_blocking(move || {
        let agent: Agent = Agent::config_builder().http_status_as_error(false).build().into();
        let (head, mut body) = agent.run(request).unwrap().into_parts();
        Response::from_parts(head, body.read_to_vec().unwrap())
    })
    .await
    .unwrap()
}

/// Asserts that `response` is a 400 carrying a `BadRequestData` problem as `application/json`.
fn assert_bad_request_data(response: &Response<Vec<u8>>) {
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(response.headers()[CONTENT_TYPE], "application/json");
    let problem: ProblemDetails = serde_json::from_slice(response.body()).unwrap();
    assert_eq!(problem.error_type, Some(ErrorType::BadRequestData));
}

#[tokio::test]
async fn a_normalized_notification_is_yielded_with_its_tenant_and_context() {
    let (url, _serving, mut notifications) = listen(|listener| listener.entities(Lossless::Normalized));
    let headers = [(&LINK, CONTEXT_LINK), (NgsiLdTenant::name(), "t1")];
    let response = send(notification(&url, &headers, NORMALIZED)).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let delivered = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
    assert_eq!(delivered.delivery().tenant().map(AsRef::as_ref), Some("t1"));
    assert_eq!(
        delivered.delivery().context().map(ToString::to_string).as_deref(),
        Some("https://example.org/context.jsonld")
    );
    let expected = Notification::<Vec<Entity<Output>>>::parse(NORMALIZED, Lossless::Normalized).unwrap();
    assert_eq!(delivered.into_notification(), expected);
}

#[tokio::test]
async fn a_simplified_notification_is_yielded() {
    let (url, _serving, mut notifications) = listen(Listener::simplified);
    assert_eq!(send(notification(&url, &[], SIMPLIFIED)).await.status(), StatusCode::NO_CONTENT);
    let delivered = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
    assert_eq!(delivered.notification(), &Notification::<Vec<SimplifiedEntity>>::parse(SIMPLIFIED).unwrap());
}

#[tokio::test]
async fn a_notification_of_entities_a_projection_reduced_is_yielded() {
    let (url, _serving, mut notifications) = listen(|listener| listener.projected(Lossless::Normalized));
    assert_eq!(send(notification(&url, &[], PROJECTED)).await.status(), StatusCode::NO_CONTENT);
    let delivered = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
    assert_eq!(delivered.notification().data()[0].id, None);
    let expected = Notification::<Vec<Entity<Output, Projected>>>::parse(PROJECTED, Lossless::Normalized).unwrap();
    assert_eq!(delivered.into_notification(), expected);
}

#[tokio::test]
async fn a_simplified_notification_of_entities_a_projection_reduced_is_yielded() {
    let (url, _serving, mut notifications) = listen(Listener::projected_simplified);
    assert_eq!(send(notification(&url, &[], PROJECTED_SIMPLIFIED)).await.status(), StatusCode::NO_CONTENT);
    let delivered = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
    let expected = Notification::<Vec<SimplifiedEntity<Projected>>>::parse(PROJECTED_SIMPLIFIED).unwrap();
    assert_eq!(delivered.into_notification(), expected);
}

/// A notification request to `url` of `body` as `application/geo+json`.
fn geo_json_notification(url: &Url, body: &str) -> Request<Vec<u8>> {
    request(Method::POST, url, &[(&CONTENT_TYPE, "application/geo+json")], body)
}

#[tokio::test]
async fn a_geo_json_notification_is_yielded_with_its_feature_collection() {
    let (url, _serving, mut notifications) = listen(|listener| listener.geo_json(Lossless::Normalized));
    assert_eq!(send(geo_json_notification(&url, GEO_JSON)).await.status(), StatusCode::NO_CONTENT);
    let delivered = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
    assert_eq!(delivered.notification().data().features.len(), 1);
    let expected = Notification::<FeatureCollection<Entity<Output>>>::parse(GEO_JSON, Lossless::Normalized).unwrap();
    assert_eq!(delivered.into_notification(), expected);
}

#[tokio::test]
async fn a_simplified_geo_json_notification_is_yielded_with_its_feature_collection() {
    let (url, _serving, mut notifications) = listen(Listener::geo_json_simplified);
    assert_eq!(send(geo_json_notification(&url, GEO_JSON_SIMPLIFIED)).await.status(), StatusCode::NO_CONTENT);
    let delivered = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
    let expected = Notification::<FeatureCollection<SimplifiedEntity>>::parse(GEO_JSON_SIMPLIFIED).unwrap();
    assert_eq!(delivered.into_notification(), expected);
}

#[tokio::test]
async fn a_context_source_notification_is_yielded() {
    let (url, _serving, mut notifications) = listen(Listener::registrations);
    assert_eq!(send(notification(&url, &[], REGISTRATIONS)).await.status(), StatusCode::NO_CONTENT);
    let delivered = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
    assert_eq!(delivered.notification(), &CSourceNotification::parse(REGISTRATIONS).unwrap());
}

#[tokio::test]
async fn a_snapshot_notification_is_yielded() {
    let (url, _serving, mut notifications) = listen(Listener::snapshots);
    assert_eq!(send(notification(&url, &[], SNAPSHOT)).await.status(), StatusCode::NO_CONTENT);
    let delivered = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
    assert_eq!(delivered.notification(), &SnapshotNotification::parse(SNAPSHOT).unwrap());
}

#[tokio::test]
async fn a_listener_taking_over_a_bound_socket_keeps_its_port_and_yields_its_notifications() {
    let socket = TcpListener::bind(LOOPBACK).unwrap();
    let address = socket.local_addr().unwrap();
    let listener = Listener::try_from(socket).unwrap();
    assert_eq!(listener.local_addr(), address);
    let (url, _serving, mut notifications) = serve_on(listener, |listener| listener.entities(Lossless::Normalized));
    assert_eq!(url.port(), Some(address.port()));
    assert_eq!(send(notification(&url, &[], NORMALIZED)).await.status(), StatusCode::NO_CONTENT);
    let delivered = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
    assert_eq!(delivered.notification().id().as_str(), "urn:ngsi-ld:Notification:1");
}

/// A listener on the loopback interface answering with a failure, then with 200 OK.
fn failing_once() -> Listener {
    Listener::bind(LOOPBACK)
        .unwrap()
        .replies([Reply::new(StatusCode::INTERNAL_SERVER_ERROR), Reply::new(StatusCode::OK)])
}

#[tokio::test]
async fn replies_are_given_in_turn_to_the_notifications_read_and_each_notification_is_yielded() {
    let (url, _serving, mut notifications) = serve_on(failing_once(), |listener| listener.entities(Lossless::Normalized));
    let mut statuses = Vec::new();
    for _ in 0..3 {
        statuses.push(send(notification(&url, &[], NORMALIZED)).await.status());
    }
    assert_eq!(statuses, [StatusCode::INTERNAL_SERVER_ERROR, StatusCode::OK, StatusCode::OK]);
    for _ in 0..3 {
        let delivered = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
        assert_eq!(delivered.notification().id().as_str(), "urn:ngsi-ld:Notification:1");
    }
}

#[tokio::test]
async fn a_request_the_listener_cannot_read_takes_no_reply() {
    let (url, _serving, _notifications) = serve_on(failing_once(), |listener| listener.entities(Lossless::Normalized));
    assert_bad_request_data(&send(request(Method::POST, &url, &[(&CONTENT_TYPE, "text/plain")], NORMALIZED)).await);
    assert_eq!(send(notification(&url, &[], NORMALIZED)).await.status(), StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn a_delayed_reply_comes_once_its_delay_has_passed_and_its_notification_is_yielded_before() {
    const DELAY: Duration = Duration::from_secs(1);
    let listener = Listener::bind(LOOPBACK).unwrap().replies([Reply::new(StatusCode::NO_CONTENT).delayed(DELAY)]);
    let (url, _serving, mut notifications) = serve_on(listener, |listener| listener.entities(Lossless::Normalized));
    let started = Instant::now();
    let sending = tokio::spawn(send(notification(&url, &[], NORMALIZED)));
    timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
    assert!(!sending.is_finished());
    assert_eq!(sending.await.unwrap().status(), StatusCode::NO_CONTENT);
    assert!(started.elapsed() >= DELAY, "{:?}", started.elapsed());
}

#[tokio::test]
async fn a_get_is_answered_with_405_and_nothing_is_yielded() {
    let (url, _serving, mut notifications) = listen(|listener| listener.entities(Lossless::Normalized));
    let response = send(request(Method::GET, &url, &[], "")).await;
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(response.headers()[ALLOW], "POST");
    // The notification sent after the GET is the first thing yielded.
    assert_eq!(send(notification(&url, &[], NORMALIZED)).await.status(), StatusCode::NO_CONTENT);
    let delivered = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
    assert_eq!(delivered.notification().id().as_str(), "urn:ngsi-ld:Notification:1");
}

#[tokio::test]
async fn a_text_body_is_answered_with_bad_request_data_and_yielded_as_a_delivery_error() {
    let (url, _serving, mut notifications) = listen(|listener| listener.entities(Lossless::Normalized));
    let response = send(request(Method::POST, &url, &[(&CONTENT_TYPE, "text/plain")], NORMALIZED)).await;
    assert_bad_request_data(&response);
    let yielded = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap();
    assert!(matches!(yielded, Err(ReceiveError::Delivery(DeliveryError::ContentType))), "{yielded:?}");
}

#[tokio::test]
async fn a_body_that_is_not_json_is_answered_with_bad_request_data_and_yielded_with_the_parse_error() {
    let (url, _serving, mut notifications) = listen(|listener| listener.entities(Lossless::Normalized));
    assert_bad_request_data(&send(notification(&url, &[], "{not json")).await);
    let yielded = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap();
    assert!(
        matches!(
            yielded,
            Err(ReceiveError::Notification(DocumentError {
                kind: ReadErrorKind::Member(MemberError::NotJson),
                ..
            }))
        ),
        "{yielded:?}"
    );
}

#[tokio::test]
async fn one_listener_serves_several_endpoints_told_apart_by_the_uri_of_each_delivery() {
    let (url, _serving, mut notifications) = listen(|listener| listener.entities(Lossless::Normalized));
    for endpoint in ["notify/1", "notify/2"] {
        let target = url.join(endpoint).unwrap();
        assert_eq!(send(notification(&target, &[], NORMALIZED)).await.status(), StatusCode::NO_CONTENT);
    }
    let mut paths = Vec::new();
    for _ in 0..2 {
        let delivered = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
        assert_eq!(delivered.delivery().headers()[CONTENT_TYPE], "application/json");
        paths.push(delivered.delivery().uri().path().to_owned());
    }
    assert_eq!(paths, ["/notify/1", "/notify/2"]);
}

#[tokio::test]
async fn a_receiver_info_header_is_read_through_the_delivery() {
    let (url, _serving, mut notifications) = listen(|listener| listener.entities(Lossless::Normalized));
    assert_eq!(
        send(notification(&url, &[(&AUTH_TOKEN, "secret")], NORMALIZED)).await.status(),
        StatusCode::NO_CONTENT
    );
    let delivered = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
    assert_eq!(
        delivered.delivery().receiver_info(&AUTH_TOKEN).map(|value| value.to_str().unwrap()),
        Some("secret")
    );
}

#[tokio::test]
async fn serving_completes_once_the_notifications_are_dropped() {
    let (_url, serving, notifications) = listen(|listener| listener.entities(Lossless::Normalized));
    drop(notifications);
    timeout(PATIENCE, serving).await.unwrap().unwrap().unwrap();
}

/// How many notifications wait to be taken before the listener given that capacity holds back its answer to the next
/// one.
const WAITING: usize = 16;

#[tokio::test]
async fn a_listener_without_a_capacity_answers_every_notification_at_once_while_none_is_taken() {
    let (url, _serving, mut notifications) = listen(|listener| listener.entities(Lossless::Normalized));
    let client = reqwest::Client::new();
    for _ in 0..4 * WAITING {
        let sent = client.post(url.as_str()).header(CONTENT_TYPE, "application/json").body(NORMALIZED).send();
        assert_eq!(timeout(PATIENCE, sent).await.unwrap().unwrap().status(), StatusCode::NO_CONTENT);
    }
    for _ in 0..4 * WAITING {
        timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
    }
}

/// The notifications of a subscription to entities in the normalized representation.
type EntityNotifications = Notifications<Notification<Vec<Entity<Output>>>>;

/// The task sending a notification over HTTP/2.
type Sending = JoinHandle<reqwest::Result<reqwest::Response>>;

/// Fills the queue of a listener of capacity [`WAITING`] over HTTP/2 and holds back one more notification: the serving
/// task, the notifications, and the task sending the notification held back.
async fn hold_back_a_notification() -> (JoinHandle<Result<(), ListenerError>>, EntityNotifications, Sending) {
    let listener = Listener::bind(LOOPBACK).unwrap().capacity(NonZeroUsize::new(WAITING).unwrap());
    let (url, serving, notifications) = serve_on(listener, |listener| listener.entities(Lossless::Normalized));
    let client = reqwest::Client::builder().http2_prior_knowledge().build().unwrap();
    let post = || client.post(url.as_str()).header(CONTENT_TYPE, "application/json").body(NORMALIZED).send();
    for _ in 0..WAITING {
        let response = post().await.unwrap();
        assert_eq!((response.version(), response.status()), (Version::HTTP_2, StatusCode::NO_CONTENT));
    }
    let held_back = tokio::spawn(post());
    sleep(Duration::from_millis(200)).await;
    assert!(!held_back.is_finished());
    (serving, notifications, held_back)
}

/// Asserts that `notifications` yield the notifications queued before serving was aborted and then end, and that the
/// notification `held_back` is never answered.
async fn assert_end_with_those_queued(mut notifications: EntityNotifications, held_back: Sending) {
    for _ in 0..WAITING {
        timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
    }
    assert!(timeout(PATIENCE, notifications.next()).await.unwrap().is_none());
    assert!(timeout(PATIENCE, held_back).await.unwrap().unwrap().is_err());
}

#[tokio::test]
async fn aborting_the_serving_task_ends_an_http2_notification_held_back_by_the_full_queue() {
    let (serving, notifications, held_back) = hold_back_a_notification().await;
    serving.abort();
    assert!(serving.await.unwrap_err().is_cancelled());
    assert_end_with_those_queued(notifications, held_back).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn aborting_the_serving_task_on_several_threads_ends_an_http2_notification_held_back_by_the_full_queue() {
    let (serving, notifications, held_back) = hold_back_a_notification().await;
    serving.abort();
    assert!(serving.await.unwrap_err().is_cancelled());
    assert_end_with_those_queued(notifications, held_back).await;
}

/// Takes the notifications right after aborting the serving task, before the task ends, which wakes the stream of the
/// notification held back.
#[tokio::test]
async fn a_notification_held_back_and_woken_as_serving_is_aborted_is_not_queued() {
    let (serving, notifications, held_back) = hold_back_a_notification().await;
    serving.abort();
    assert_end_with_those_queued(notifications, held_back).await;
    assert!(serving.await.unwrap_err().is_cancelled());
}

/// Notifications compacted against the `@context` a subscription names for them, read under its active context.
#[cfg(feature = "linked-data")]
mod user_contexts {
    use crate::{LOOPBACK, PATIENCE, assert_bad_request_data, notification, send, serve_on};
    use http::StatusCode;
    use ngsi_ld::{
        linked_data::{ActiveContext, ContextProcessor},
        model::{Attribute, Context, ContextEntry, DocumentError, InlineContext, Lossless, MemberError, TaggedString, Value},
        receiver::{Listener, ReceiveError},
        subscription::ReadErrorKind,
    };
    use pretty_assertions::assert_eq;
    use tokio::time::timeout;

    /// The active context of the inline `@context` `json`.
    async fn active(json: &str) -> ActiveContext {
        let context = Context::Single(ContextEntry::Inline(json.parse::<InlineContext>().unwrap()));
        ContextProcessor::try_new().unwrap().process_offline(&context).await.unwrap()
    }

    /// A notification of a vehicle whose one attribute, `a`, is `attribute`, its types named by the alias `t`.
    fn aliased(attribute: &str) -> String {
        format!(
            r#"{{"id":"urn:ngsi-ld:Notification:1","t":"Notification","subscriptionId":"urn:ngsi-ld:Subscription:1","notifiedAt":"2024-05-01T10:00:00Z","data":[{{"id":"urn:ngsi-ld:Vehicle:A4567","t":"Vehicle","a":{attribute}}}]}}"#
        )
    }

    #[tokio::test]
    async fn a_listener_with_an_active_context_reads_each_notification_under_it() {
        let listener = Listener::bind(LOOPBACK)
            .unwrap()
            .active_context(active(r#"{"t": "@type", "@language": "de"}"#).await);
        let (url, _serving, mut notifications) = serve_on(listener, |listener| listener.entities(Lossless::Normalized));
        let body = aliased(r#"{"t":"Property","value":"Mercedes"}"#);
        assert_eq!(send(notification(&url, &[], &body)).await.status(), StatusCode::NO_CONTENT);
        let delivered = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap().unwrap();
        let Attribute::Property(brand) = delivered.notification().data()[0].attribute(&"a".parse().unwrap()).unwrap().first() else {
            panic!("expected a Property")
        };
        assert_eq!(brand.value(), &Value::from(TaggedString::new("Mercedes", "de".parse().unwrap())));
    }

    #[tokio::test]
    async fn values_the_core_term_cannot_hold_are_answered_with_bad_request_data_and_yielded_as_the_notification_error() {
        let listener = Listener::bind(LOOPBACK)
            .unwrap()
            .active_context(active(r#"{"t": "@type", "vals": "https://uri.etsi.org/ngsi-ld/hasValueList"}"#).await);
        let (url, _serving, mut notifications) = serve_on(listener, |listener| listener.entities(Lossless::Normalized));
        let body = aliased(r#"{"t":"ListProperty","vals":[1,2]}"#);
        assert_bad_request_data(&send(notification(&url, &[], &body)).await);
        let yielded = timeout(PATIENCE, notifications.next()).await.unwrap().unwrap();
        let Err(ReceiveError::Notification(DocumentError { path, kind, .. })) = yielded else {
            panic!("expected the error of the notification, found {yielded:?}")
        };
        assert!(matches!(kind, ReadErrorKind::Member(MemberError::ContainerMismatch)), "{kind:?}");
        assert_eq!(path.to_string(), "data.0.a.vals");
    }
}
