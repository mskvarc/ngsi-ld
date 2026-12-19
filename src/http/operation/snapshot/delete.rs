//! Delete Snapshot (NGSI-LD clauses 5.16.5 and 6.37.3.3).

use crate::{http::path::ResourcePath, snapshot::SnapshotId};

/// Deletes a snapshot.
///
/// NGSI-LD clause 5.16.5 defines the operation. Its request is `DELETE /snapshots/{snapshotId}` (clause 6.37.3.3),
/// answered 204.
///
/// The struct is `#[non_exhaustive]`: later versions of the specification add parameters to the operation.
///
/// ```
/// use iri_rs::iri;
/// use ngsi_ld::{
///     http::{
///         ApiEndpoint,
///         operation::{DeleteSnapshot, Operation},
///     },
///     snapshot::SnapshotId,
/// };
/// use url::Url;
///
/// let endpoint = ApiEndpoint::builder()
///     .base_url(Url::parse("http://broker.test/ngsi-ld/v1/")?)
///     .build()?;
/// let id = SnapshotId::from(iri!("urn:ngsi-ld:Snapshot:1"));
/// let request = DeleteSnapshot::builder()
///     .id(&id)
///     .build()
///     .to_request(&endpoint)?;
/// assert_eq!(request.method(), "DELETE");
/// assert_eq!(
///     request.uri(),
///     "http://broker.test/ngsi-ld/v1/snapshots/urn:ngsi-ld:Snapshot:1"
/// );
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, bon::Builder)]
#[non_exhaustive]
pub struct DeleteSnapshot<'a> {
    /// The snapshot.
    pub id: &'a SnapshotId,
}

delete_resource!(DeleteSnapshot => ResourcePath::snapshot);
