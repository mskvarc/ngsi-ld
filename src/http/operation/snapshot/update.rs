//! Update Snapshot Status (NGSI-LD clauses 5.16.4 and 6.37.3.2).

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
    snapshot::{Snapshot, SnapshotFragment, SnapshotId},
};
use bytes::Bytes;
use http::{Method, Request, Response};

/// Updates a snapshot.
///
/// NGSI-LD clause 5.16.4 defines the operation. Its request is `PATCH /snapshots/{snapshotId}` with the
/// [`SnapshotFragment`] as the body (clause 6.37.3.2), answered 200 with the updated snapshot, so the request asks for
/// `application/json`.
///
/// The struct is `#[non_exhaustive]`: later versions of the specification add parameters to the operation.
///
/// ```
/// use iri_rs::iri;
/// use ngsi_ld::{
///     http::{
///         ApiEndpoint,
///         operation::{Operation, UpdateSnapshot},
///     },
///     snapshot::{SnapshotFragment, SnapshotId},
/// };
/// use url::Url;
///
/// let endpoint = ApiEndpoint::builder()
///     .base_url(Url::parse("http://broker.test/ngsi-ld/v1/")?)
///     .build()?;
/// let id = SnapshotId::from(iri!("urn:ngsi-ld:Snapshot:1"));
/// let longer = SnapshotFragment::builder()
///     .lifetime("PT2H".parse()?)
///     .build()?;
/// let request = UpdateSnapshot::builder()
///     .id(&id)
///     .fragment(&longer)
///     .build()
///     .to_request(&endpoint)?;
/// assert_eq!(request.method(), "PATCH");
/// assert_eq!(
///     request.uri(),
///     "http://broker.test/ngsi-ld/v1/snapshots/urn:ngsi-ld:Snapshot:1"
/// );
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, bon::Builder)]
#[non_exhaustive]
pub struct UpdateSnapshot<'a> {
    /// The snapshot.
    pub id: &'a SnapshotId,
    /// The changes.
    pub fragment: &'a SnapshotFragment,
}

impl Sealed for UpdateSnapshot<'_> {}

impl Operation for UpdateSnapshot<'_> {
    type Outcome = Snapshot<Output>;

    fn decode(&self, context: &ResponseContext, response: Response<Bytes>) -> Result<Snapshot<Output>, ResponseError> {
        READER.decode_one(context, response)
    }
}

impl BuildsRequest for UpdateSnapshot<'_> {
    fn scoped_request(&self, endpoint: &ApiEndpoint, scope: RequestScope<'_>) -> Result<Request<Bytes>, RequestError> {
        RequestParts::resource(Method::PATCH, ResourcePath::snapshot(self.id), QueryString::default())
            .with_body(self.fragment.to_object())
            .accepting(NgsiLdMediaType::Json)
            .into_request(endpoint, scope)
    }

    /// The binding names the snapshot (clause 5.16.4.3), so the body need not carry the `type` of its fragment.
    #[cfg(feature = "scripted")]
    fn implied_members(&self) -> &'static [&'static str] {
        &["type"]
    }
}
