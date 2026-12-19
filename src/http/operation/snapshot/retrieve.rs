//! Retrieve Snapshot Status (NGSI-LD clauses 5.16.3 and 6.37.3.1).

use crate::{
    http::{
        ApiEndpoint,
        RequestError,
        ResponseContext,
        ResponseError,
        operation::{
            Operation,
            sealed::{BuildsRequest, Sealed},
            snapshot::READER,
        },
        path::ResourcePath,
        query_string::QueryString,
        request::{RequestParts, scope::RequestScope},
    },
    model::{NgsiLdMediaType, Output},
    snapshot::{Snapshot, SnapshotId},
};
use bytes::Bytes;
use http::{Method, Request, Response};

/// Retrieves a snapshot and its status.
///
/// NGSI-LD clause 5.16.3 defines the operation. Its request is `GET /snapshots/{snapshotId}` (clause 6.37.3.1),
/// answered 200 with the snapshot.
///
/// The struct is `#[non_exhaustive]`: later versions of the specification add parameters to the operation.
///
/// ```
/// use iri_rs::iri;
/// use ngsi_ld::{
///     http::{
///         ApiEndpoint,
///         operation::{Operation, RetrieveSnapshot},
///     },
///     snapshot::SnapshotId,
/// };
/// use url::Url;
///
/// let endpoint = ApiEndpoint::builder()
///     .base_url(Url::parse("http://broker.test/ngsi-ld/v1/")?)
///     .build()?;
/// let id = SnapshotId::from(iri!("urn:ngsi-ld:Snapshot:1"));
/// let request = RetrieveSnapshot::builder()
///     .id(&id)
///     .build()
///     .to_request(&endpoint)?;
/// assert_eq!(request.method(), "GET");
/// assert_eq!(
///     request.uri(),
///     "http://broker.test/ngsi-ld/v1/snapshots/urn:ngsi-ld:Snapshot:1"
/// );
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, bon::Builder)]
#[non_exhaustive]
pub struct RetrieveSnapshot<'a> {
    /// The snapshot.
    pub id: &'a SnapshotId,
}

impl Sealed for RetrieveSnapshot<'_> {}

impl Operation for RetrieveSnapshot<'_> {
    type Outcome = Snapshot<Output>;

    fn decode(&self, context: &ResponseContext, response: Response<Bytes>) -> Result<Snapshot<Output>, ResponseError> {
        READER.decode_one(context, response)
    }
}

impl BuildsRequest for RetrieveSnapshot<'_> {
    fn scoped_request(&self, endpoint: &ApiEndpoint, scope: RequestScope<'_>) -> Result<Request<Bytes>, RequestError> {
        RequestParts::resource(Method::GET, ResourcePath::snapshot(self.id), QueryString::default())
            .accepting(NgsiLdMediaType::Json)
            .into_request(endpoint, scope)
    }
}
