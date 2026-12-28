//! A broker of numbered vehicles, in memory: it pages them by `limit` and `offset`, links the next page, and changes, fails
//! or hangs at the requests a test names.

use bytes::Bytes;
use headers::Header;
use http::{Request, Response, header};
use ngsi_ld::{
    client::{Client, Transport},
    http::headers::NgsiLdResultsCount,
    model::EntityId,
};
use serde_json::{Value, json};
use std::{collections::HashMap, future, sync::Mutex};
use url::Url;

/// The API root the client sends to.
const ROOT: &str = "http://broker.test/ngsi-ld/v1/";

/// The transport's error; the fleet answers every request, so it is never returned.
#[derive(Debug, thiserror::Error)]
#[error("the fleet is unreachable")]
pub(crate) struct Unreachable;

/// A change of the vehicles, by their numbers.
type Change = fn(&mut Vec<usize>);

/// The broker.
#[derive(Debug)]
pub(crate) struct Fleet {
    vehicles: Mutex<Vec<usize>>,
    requests: Mutex<Vec<Request<Bytes>>>,
    changes: HashMap<usize, Change>,
    failing: Vec<usize>,
    hanging: Vec<usize>,
    paging: Paging,
}

/// Whether the broker pages by the `offset` asked for, which clause 5.5.9.2 leaves to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Paging {
    ByOffset,
    ByLinksAlone,
}

impl Fleet {
    /// A fleet of the vehicles 0 to `size`.
    pub(crate) fn of(size: usize) -> Fleet {
        Fleet {
            vehicles: Mutex::new((0..size).collect()),
            requests: Mutex::default(),
            changes: HashMap::new(),
            failing: Vec::new(),
            hanging: Vec::new(),
            paging: Paging::ByOffset,
        }
    }

    /// Applies `change` before the request `number`, counting from 1.
    pub(crate) fn before_request(mut self, number: usize, change: Change) -> Fleet {
        self.changes.insert(number, change);
        self
    }

    /// Answers the requests `numbers` with 500.
    pub(crate) fn failing_requests(mut self, numbers: impl IntoIterator<Item = usize>) -> Fleet {
        self.failing.extend(numbers);
        self
    }

    /// Never answers the requests `numbers`.
    pub(crate) fn hanging_requests(mut self, numbers: impl IntoIterator<Item = usize>) -> Fleet {
        self.hanging.extend(numbers);
        self
    }

    /// Answers every request with the first page.
    pub(crate) fn ignoring_the_offset(mut self) -> Fleet {
        self.paging = Paging::ByLinksAlone;
        self
    }

    /// The requests received.
    pub(crate) fn requests(&self) -> Vec<Request<Bytes>> {
        self.requests.lock().unwrap().clone()
    }

    /// The method, path and query of the requests received.
    pub(crate) fn requested(&self) -> Vec<String> {
        self.requests()
            .iter()
            .map(|request| format!("{} {}", request.method(), request.uri().path_and_query().unwrap()))
            .collect()
    }

    /// The page `request` asks for.
    fn page(&self, request: &Request<Bytes>) -> Response<Bytes> {
        let url = Url::parse(&request.uri().to_string()).unwrap();
        let parameter = |name: &str| url.query_pairs().find(|(key, _)| key == name).map(|(_, value)| value.into_owned());
        let limit = parameter("limit").map_or(10, |limit| limit.parse().unwrap());
        let offset: usize = match self.paging {
            Paging::ByOffset => parameter("offset").map_or(0, |offset| offset.parse().unwrap()),
            Paging::ByLinksAlone => 0,
        };
        let vehicles = self.vehicles.lock().unwrap();
        let page: Vec<Value> = vehicles
            .iter()
            .skip(offset)
            .take(limit)
            .map(|&number| json!({"id": vehicle_id(number), "type": "Vehicle"}))
            .collect();
        let next = offset + page.len();
        let body = if request.headers()[header::ACCEPT] == "application/geo+json" {
            json!({"type": "FeatureCollection", "features": page.iter().map(feature).collect::<Vec<_>>()})
        } else {
            Value::Array(page)
        };
        let mut response = Response::builder().header(NgsiLdResultsCount::name(), vehicles.len());
        if next < vehicles.len() {
            let link = format!(r#"<{ROOT}entities?type=Vehicle&format=simplified&limit={limit}&offset={next}>; rel="next"; type="application/json""#);
            response = response.header(header::LINK, link);
        }
        response.body(Bytes::from(body.to_string())).unwrap()
    }
}

impl Transport for Fleet {
    type Error = Unreachable;

    async fn send(&self, request: Request<Bytes>) -> Result<Response<Bytes>, Unreachable> {
        let number = {
            let mut requests = self.requests.lock().unwrap();
            requests.push(request.clone());
            requests.len()
        };
        if self.hanging.contains(&number) {
            future::pending::<()>().await;
        }
        if let Some(change) = self.changes.get(&number) {
            change(&mut self.vehicles.lock().unwrap());
        }
        if self.failing.contains(&number) {
            let problem = json!({"type": "https://uri.etsi.org/ngsi-ld/errors/InternalError"});
            return Ok(Response::builder().status(500).body(Bytes::from(problem.to_string())).unwrap());
        }
        Ok(self.page(&request))
    }
}

/// The vehicle `vehicle` as a Feature.
fn feature(vehicle: &Value) -> Value {
    json!({"id": vehicle["id"], "type": "Feature", "geometry": null, "properties": {"type": vehicle["type"]}})
}

/// A client of `fleet`.
pub(crate) fn client(fleet: &Fleet) -> Client<&Fleet> {
    Client::builder().base_url(Url::parse(ROOT).unwrap()).transport(fleet).build().unwrap()
}

/// The id of the vehicle `number`.
pub(crate) fn vehicle_id(number: usize) -> EntityId {
    format!("urn:ngsi-ld:Vehicle:{number:03}").parse().unwrap()
}

/// The ids of the vehicles `numbers`.
pub(crate) fn vehicle_ids(numbers: impl IntoIterator<Item = usize>) -> Vec<EntityId> {
    numbers.into_iter().map(vehicle_id).collect()
}
