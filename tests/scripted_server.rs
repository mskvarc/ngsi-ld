//! Scripts served on a socket by `scripted::Server`: a client reaches a script over HTTP/1.1 and HTTP/2, the script
//! keeps each request as the client sent it, the server takes over a socket already bound, routes each request to the
//! script below whose root it is, gives a delayed answer once its delay has passed, refuses a body over its limit and
//! goes on serving, answers in the HTTP version of each request, answers concurrent requests, and closes its socket
//! once its task ends. Remote contexts are served the same way, alone or beside a script on one port.

use bytes::Bytes;
use headers::{ETag, HeaderMapExt};
use http::{Method, Response, StatusCode, Version};
use iri_rs::{IriRefBuf, iri};
use ngsi_ld::{
    client::{Client, ReqwestTransport, Transport},
    http::{
        ApiEndpoint,
        CreateOutcome,
        Page,
        ResponseContext,
        headers::OptionalHeader,
        operation::{CreateEntity, Head, Operation, QueryEntities, RetrieveEntity},
    },
    model::{Entity, EntityId, Lossless, Output},
    query::SelectorType,
    scripted::{Answer, Calls, Expectation, Script, Server, ServerError},
};
use pretty_assertions::assert_eq;
use std::{
    io::{BufRead, BufReader, ErrorKind, Write},
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use tokio::{
    net::{TcpListener as AsyncTcpListener, TcpStream as AsyncTcpStream},
    task::{self, JoinHandle, JoinSet},
    time::sleep,
};
use url::Url;

/// Remote contexts served on a socket, alone and beside a script.
#[path = "scripted_server/remote_contexts.rs"]
mod remote_contexts;

/// The address the servers bind: the loopback interface, on a port the system chooses.
const LOOPBACK: SocketAddr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0));

/// The entity type the queries select.
fn vehicles() -> SelectorType {
    "Vehicle".parse().unwrap()
}

/// A vehicle as a broker returns it.
fn returned_vehicle(id: EntityId, speed: u32) -> Entity<Output> {
    Entity::output_builder().id(id).entity_type("Vehicle").property("speed", speed).build().unwrap()
}

/// The page of the two fast vehicles the script answers with.
fn fast_vehicles() -> Page<Entity<Output>> {
    Page::builder()
        .items([
            returned_vehicle(iri!("urn:ngsi-ld:Vehicle:A4567").into(), 80),
            returned_vehicle(iri!("urn:ngsi-ld:Vehicle:B9211").into(), 95),
        ])
        .total(2)
        .build()
}

/// Asserts that `page` holds the items and the total of [`fast_vehicles`].
fn assert_fast_vehicles(page: &Page<Entity<Output>>) {
    let expected = fast_vehicles();
    assert_eq!((page.items(), page.total()), (expected.items(), expected.total()));
}

/// A script answering as `endpoint` the query of the vehicles, `calls` times, with [`fast_vehicles`].
fn query_script(endpoint: ApiEndpoint, calls: Calls) -> Arc<Script> {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let expectation = Expectation::of(&query).answer(Answer::outcome(fast_vehicles())).calls(calls);
    Arc::new(Script::builder().endpoint(endpoint).expectation(expectation).build().unwrap())
}

/// A client sending to `endpoint` over `reqwest` with its default settings.
fn client(endpoint: &ApiEndpoint) -> Client<ReqwestTransport> {
    Client::builder()
        .base_url(endpoint.base_url().clone())
        .transport(ReqwestTransport::try_default().unwrap())
        .build()
        .unwrap()
}

#[tokio::test]
async fn a_client_over_reqwest_queries_the_entities_a_served_script_answers() {
    let server = Server::bind(LOOPBACK).unwrap();
    let endpoint = server.endpoint().unwrap();
    assert_eq!(endpoint.base_url().as_str(), format!("http://{}/ngsi-ld/v1/", server.local_addr()));
    let script = query_script(endpoint.clone(), Calls::Exactly(1));
    let serving = tokio::spawn(server.serve([Arc::clone(&script)]).unwrap());
    let page = client(&endpoint).entities().query().entity_type("Vehicle").send().await.unwrap();
    assert_fast_vehicles(&page);
    script.verify().unwrap();
    serving.abort();
}

#[tokio::test]
async fn a_client_speaking_http2_from_the_start_is_answered_over_http2() {
    let server = Server::bind(LOOPBACK).unwrap();
    let endpoint = server.endpoint().unwrap();
    let script = query_script(endpoint.clone(), Calls::Exactly(1));
    let serving = tokio::spawn(server.serve([Arc::clone(&script)]).unwrap());
    let transport = ReqwestTransport::new(reqwest::Client::builder().http2_prior_knowledge().build().unwrap());
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let request = query.to_request(&endpoint).unwrap();
    let context = ResponseContext::new(&request);
    let response = transport.send(request).await.unwrap();
    assert_eq!(response.version(), Version::HTTP_2);
    assert_fast_vehicles(&query.decode(&context, response).unwrap());
    script.verify().unwrap();
    serving.abort();
}

#[tokio::test]
async fn a_served_script_keeps_each_request_as_the_client_sent_it() {
    let server = Server::bind(LOOPBACK).unwrap();
    let endpoint = server.endpoint().unwrap();
    let vehicle = Entity::builder()
        .id(iri!("urn:ngsi-ld:Vehicle:A4567"))
        .entity_type("Vehicle")
        .property("speed", 80)
        .build()
        .unwrap();
    let create = CreateEntity::builder().entity(&vehicle).build();
    let created = CreateOutcome::Created {
        location: OptionalHeader::Valid(IriRefBuf::new("/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567".to_owned()).unwrap()),
    };
    let expectation = Expectation::of(&create).answer(Answer::outcome(created));
    let script = Arc::new(Script::builder().endpoint(endpoint.clone()).expectation(expectation).build().unwrap());
    let serving = tokio::spawn(server.serve([Arc::clone(&script)]).unwrap());
    client(&endpoint).entities().create(&vehicle).send().await.unwrap();
    let [received] = <[_; 1]>::try_from(script.received()).unwrap();
    assert_eq!(received.method(), Method::POST);
    assert_eq!(received.uri().path(), "/ngsi-ld/v1/entities");
    assert_eq!(received.body(), create.to_request(&endpoint).unwrap().body());
    script.verify().unwrap();
    serving.abort();
}

#[test]
fn a_server_is_bound_and_names_its_endpoint_outside_a_runtime() {
    let server = Server::bind(LOOPBACK).unwrap();
    assert_eq!(server.endpoint().unwrap().base_url().port(), Some(server.local_addr().port()));
}

/// Accepts every connection on a copy of `socket` and closes it unanswered, as a server that has not started yet does,
/// until the task is aborted.
fn refuse(socket: &TcpListener) -> JoinHandle<()> {
    let copy = socket.try_clone().unwrap();
    copy.set_nonblocking(true).unwrap();
    let copy = AsyncTcpListener::from_std(copy).unwrap();
    tokio::spawn(async move {
        while let Ok((connection, _)) = copy.accept().await {
            drop(connection);
        }
    })
}

#[tokio::test]
async fn a_server_taking_over_a_socket_that_refused_connections_serves_on_its_port() {
    let socket = TcpListener::bind(LOOPBACK).unwrap();
    let address = socket.local_addr().unwrap();
    let refusing = refuse(&socket);
    assert!(reqwest::get(format!("http://{address}/ngsi-ld/v1/entities?type=Vehicle")).await.is_err());
    refusing.abort();
    assert!(refusing.await.unwrap_err().is_cancelled());
    let server = Server::try_from(socket).unwrap();
    assert_eq!(server.local_addr(), address);
    let endpoint = server.endpoint().unwrap();
    let script = query_script(endpoint.clone(), Calls::Exactly(1));
    let serving = tokio::spawn(server.serve([Arc::clone(&script)]).unwrap());
    assert_fast_vehicles(&client(&endpoint).entities().query().entity_type("Vehicle").send().await.unwrap());
    script.verify().unwrap();
    serving.abort();
}

/// The endpoint whose API root is `/{prefix}/ngsi-ld/v1/` under the address of `server`.
fn endpoint_under(server: &Server, prefix: &str) -> ApiEndpoint {
    let base_url = Url::parse(&format!("http://{}/{prefix}/ngsi-ld/v1/", server.local_addr())).unwrap();
    ApiEndpoint::builder().base_url(base_url).build().unwrap()
}

/// A script answering as `endpoint` the query of the vehicles with the page of the one vehicle `id`.
fn one_vehicle_script(endpoint: ApiEndpoint, id: &str) -> Arc<Script> {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let page = Page::builder().items([returned_vehicle(id.parse().unwrap(), 80)]).total(1).build();
    let expectation = Expectation::of(&query).answer(Answer::outcome(page));
    Arc::new(Script::builder().endpoint(endpoint).expectation(expectation).build().unwrap())
}

/// The ids of the vehicles a query sent to `endpoint` returns.
async fn queried_ids(endpoint: &ApiEndpoint) -> Vec<String> {
    let page = client(endpoint).entities().query().entity_type("Vehicle").send().await.unwrap();
    page.items().iter().map(|vehicle| vehicle.id.to_string()).collect()
}

#[tokio::test]
async fn each_request_goes_to_the_script_below_whose_root_it_is() {
    let server = Server::bind(LOOPBACK).unwrap();
    let (east, west) = (endpoint_under(&server, "east"), endpoint_under(&server, "west"));
    let east_script = one_vehicle_script(east.clone(), "urn:ngsi-ld:Vehicle:E1");
    let west_script = one_vehicle_script(west.clone(), "urn:ngsi-ld:Vehicle:W1");
    let serving = tokio::spawn(server.serve([Arc::clone(&east_script), Arc::clone(&west_script)]).unwrap());
    assert_eq!(queried_ids(&east).await, ["urn:ngsi-ld:Vehicle:E1"]);
    assert_eq!(queried_ids(&west).await, ["urn:ngsi-ld:Vehicle:W1"]);
    east_script.verify().unwrap();
    west_script.verify().unwrap();
    serving.abort();
}

#[tokio::test]
async fn a_request_below_no_root_is_answered_with_404_and_reaches_no_script() {
    let server = Server::bind(LOOPBACK).unwrap();
    let address = server.local_addr();
    let east_script = one_vehicle_script(endpoint_under(&server, "east"), "urn:ngsi-ld:Vehicle:E1");
    let serving = tokio::spawn(server.serve([Arc::clone(&east_script)]).unwrap());
    let response = reqwest::get(format!("http://{address}/west/ngsi-ld/v1/entities?type=Vehicle")).await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert!(east_script.received().is_empty());
    serving.abort();
}

#[tokio::test]
async fn the_script_whose_root_is_the_longest_a_path_is_below_answers_it() {
    let server = Server::bind(LOOPBACK).unwrap();
    let address = server.local_addr();
    let everywhere = ApiEndpoint::builder()
        .base_url(Url::parse(&format!("http://{address}/")).unwrap())
        .build()
        .unwrap();
    let catch_all = Arc::new(Script::builder().endpoint(everywhere).build().unwrap());
    let east = endpoint_under(&server, "east");
    let east_script = one_vehicle_script(east.clone(), "urn:ngsi-ld:Vehicle:E1");
    let serving = tokio::spawn(server.serve([Arc::clone(&catch_all), Arc::clone(&east_script)]).unwrap());
    assert_eq!(queried_ids(&east).await, ["urn:ngsi-ld:Vehicle:E1"]);
    let response = reqwest::get(format!("http://{address}/west/ngsi-ld/v1/entities?type=Vehicle")).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    east_script.verify().unwrap();
    let [stray] = catch_all.verify().unwrap_err().requests().to_vec().try_into().unwrap();
    assert_eq!(stray.uri(), "/west/ngsi-ld/v1/entities?type=Vehicle");
    serving.abort();
}

#[tokio::test]
async fn two_scripts_answering_below_the_same_root_are_refused() {
    let server = Server::bind(LOOPBACK).unwrap();
    let first = one_vehicle_script(endpoint_under(&server, "east"), "urn:ngsi-ld:Vehicle:E1");
    let elsewhere = ApiEndpoint::builder()
        .base_url(Url::parse("http://source.test/east/ngsi-ld/v1/").unwrap())
        .build()
        .unwrap();
    let second = one_vehicle_script(elsewhere, "urn:ngsi-ld:Vehicle:E2");
    let Err(error) = server.serve([first, second]) else {
        panic!("two scripts below one root were served")
    };
    assert!(
        matches!(&error, ServerError::SharedRoot { base_url } if base_url.as_str() == "http://source.test/east/ngsi-ld/v1/"),
        "{error:?}"
    );
}

/// A script answering as `endpoint` the query of the vehicles with [`fast_vehicles`], the first time once `delay` has
/// passed, then at once.
fn delayed_query_script(endpoint: ApiEndpoint, delay: Duration) -> Arc<Script> {
    let vehicles = vehicles();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let expectation = Expectation::of(&query)
        .answer(Answer::outcome(fast_vehicles()).delayed(delay))
        .then(Answer::outcome(fast_vehicles()));
    Arc::new(Script::builder().endpoint(endpoint).expectation(expectation).build().unwrap())
}

#[tokio::test]
async fn a_delayed_answer_arrives_once_its_delay_has_passed_and_the_next_answer_at_once() {
    const DELAY: Duration = Duration::from_millis(400);
    let server = Server::bind(LOOPBACK).unwrap();
    let endpoint = server.endpoint().unwrap();
    let script = delayed_query_script(endpoint.clone(), DELAY);
    let serving = tokio::spawn(server.serve([Arc::clone(&script)]).unwrap());
    let client = client(&endpoint);
    let started = Instant::now();
    assert_fast_vehicles(&client.entities().query().entity_type("Vehicle").send().await.unwrap());
    assert!(started.elapsed() >= DELAY, "{:?}", started.elapsed());
    let started = Instant::now();
    assert_fast_vehicles(&client.entities().query().entity_type("Vehicle").send().await.unwrap());
    assert!(started.elapsed() < DELAY, "{:?}", started.elapsed());
    script.verify().unwrap();
    serving.abort();
}

#[tokio::test]
async fn a_client_that_stops_waiting_before_the_delay_has_passed_gets_no_answer() {
    let server = Server::bind(LOOPBACK).unwrap();
    let endpoint = server.endpoint().unwrap();
    let script = delayed_query_script(endpoint.clone(), Duration::from_secs(60));
    let serving = tokio::spawn(server.serve([Arc::clone(&script)]).unwrap());
    let impatient = reqwest::Client::builder().timeout(Duration::from_millis(200)).build().unwrap();
    let error = impatient.get(format!("{}entities?type=Vehicle", endpoint.base_url())).send().await.unwrap_err();
    assert!(error.is_timeout(), "{error:?}");
    assert_eq!(script.received().len(), 1);
    serving.abort();
}

/// The size of a body just over the 16 MiB a server collects.
const OVERSIZED: usize = 17 * 1024 * 1024;

/// Posts a body of [`OVERSIZED`] bytes to the server at `address` over HTTP/1.1, and returns the status line of its
/// answer.
///
/// The body is sent on a thread of its own while the answer is read, since the server answers before it has read the
/// whole body.
fn post_oversized(address: SocketAddr) -> String {
    let stream = TcpStream::connect(address).unwrap();
    let mut writer = stream.try_clone().unwrap();
    let sending = thread::spawn(move || {
        let head = format!("POST /ngsi-ld/v1/entities HTTP/1.1\r\nhost: {address}\r\ncontent-type: application/json\r\ncontent-length: {OVERSIZED}\r\n\r\n");
        writer.write_all(head.as_bytes())?;
        writer.write_all(&vec![b' '; OVERSIZED])
    });
    let mut status_line = String::new();
    BufReader::new(stream).read_line(&mut status_line).unwrap();
    // The server stops reading at its limit and closes the connection, so the rest of the body may meet a closed
    // connection: how the sending ended is not asserted.
    let _ = sending.join();
    status_line
}

#[tokio::test]
async fn a_body_over_16_mib_is_answered_with_413_and_the_server_goes_on_serving() {
    let server = Server::bind(LOOPBACK).unwrap();
    let address = server.local_addr();
    let endpoint = server.endpoint().unwrap();
    let script = query_script(endpoint.clone(), Calls::Exactly(1));
    let serving = tokio::spawn(server.serve([Arc::clone(&script)]).unwrap());
    let status_line = task::spawn_blocking(move || post_oversized(address)).await.unwrap();
    assert!(status_line.starts_with("HTTP/1.1 413 "), "{status_line}");
    let page = client(&endpoint).entities().query().entity_type("Vehicle").send().await.unwrap();
    assert_fast_vehicles(&page);
    // The refused body never reached the script, so it recorded no unmatched request.
    script.verify().unwrap();
    serving.abort();
}

/// How many requests the concurrency test sends at once.
const CONCURRENT: u32 = 32;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_requests_are_all_answered() {
    let server = Server::bind(LOOPBACK).unwrap();
    let endpoint = server.endpoint().unwrap();
    let script = query_script(endpoint.clone(), Calls::Exactly(CONCURRENT));
    let serving = tokio::spawn(server.serve([Arc::clone(&script)]).unwrap());
    let client = Arc::new(client(&endpoint));
    let mut requests = JoinSet::new();
    for _ in 0..CONCURRENT {
        let client = Arc::clone(&client);
        requests.spawn(async move { client.entities().query().entity_type("Vehicle").send().await });
    }
    let mut answered = 0;
    while let Some(page) = requests.join_next().await {
        assert_fast_vehicles(&page.unwrap().unwrap());
        answered += 1;
    }
    assert_eq!(answered, CONCURRENT);
    script.verify().unwrap();
    serving.abort();
}

#[tokio::test]
async fn a_head_scripted_in_another_http_version_is_answered_in_the_version_of_the_request() {
    let server = Server::bind(LOOPBACK).unwrap();
    let endpoint = server.endpoint().unwrap();
    let id = EntityId::from(iri!("urn:ngsi-ld:Vehicle:A4567"));
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let head = Head::new(&retrieve);
    let mut received = Response::new(Bytes::new());
    *received.status_mut() = StatusCode::NO_CONTENT;
    *received.version_mut() = Version::HTTP_3;
    received.headers_mut().typed_insert("\"v1\"".parse::<ETag>().unwrap());
    let scripted = head.decode(&ResponseContext::new(&head.to_request(&endpoint).unwrap()), received).unwrap();
    assert_eq!(scripted.version(), Version::HTTP_3);
    let expectation = Expectation::of(&head).answer(Answer::outcome(scripted)).calls(Calls::Exactly(2));
    let script = Arc::new(Script::builder().endpoint(endpoint.clone()).expectation(expectation).build().unwrap());
    let serving = tokio::spawn(server.serve([Arc::clone(&script)]).unwrap());
    let transport = ReqwestTransport::try_default().unwrap();
    for _ in 0..2 {
        let request = head.to_request(&endpoint).unwrap();
        let context = ResponseContext::new(&request);
        let response = transport.send(request).await.unwrap();
        assert_eq!(response.version(), Version::HTTP_11);
        assert!(head.decode(&context, response).unwrap().typed::<ETag>().is_valid());
    }
    script.verify().unwrap();
    serving.abort();
}

/// The error of the first refused connection to `address`, trying every 50 ms for a second.
async fn refusal(address: SocketAddr) -> ErrorKind {
    for _ in 0..20 {
        match AsyncTcpStream::connect(address).await {
            Err(error) => return error.kind(),
            Ok(_) => sleep(Duration::from_millis(50)).await,
        }
    }
    panic!("{address} still accepts connections");
}

#[tokio::test]
async fn once_the_serving_task_is_aborted_a_new_connection_is_refused() {
    let server = Server::bind(LOOPBACK).unwrap();
    let address = server.local_addr();
    let script = query_script(server.endpoint().unwrap(), Calls::Any);
    let serving = tokio::spawn(server.serve([script]).unwrap());
    AsyncTcpStream::connect(address).await.unwrap();
    serving.abort();
    assert!(serving.await.unwrap_err().is_cancelled());
    assert_eq!(refusal(address).await, ErrorKind::ConnectionRefused);
}
