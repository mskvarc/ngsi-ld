//! Update `EntityMap` (NGSI-LD clauses 5.14.2 and 6.32.3.2).

use crate::{
    http::{
        ApiEndpoint,
        RequestError,
        ResponseContext,
        ResponseError,
        operation::{
            Operation,
            no_content::decode_no_content,
            sealed::{BuildsRequest, Sealed},
        },
        path::ResourcePath,
        query_string::QueryString,
        request::{RequestParts, scope::RequestScope},
    },
    registration::{EntityMapFragment, EntityMapId},
};
use bytes::Bytes;
use http::{Method, Request, Response};

/// Applies an [`EntityMapFragment`] to an entity map: moves its expiry.
///
/// Its request is `PATCH /entityMaps/{entityMapId}` (NGSI-LD clause 6.32.3.2).
///
/// A broker ignores the output-only members a client could add (clause 5.14.2.4), so the expiry is the one member a
/// client can change. The body is the fragment: `type` and the members it changes, without `id`, as the path names
/// the map.
///
/// The struct is `#[non_exhaustive]`: later versions of the specification add parameters to the operation.
///
/// ```
/// use iri_rs::iri;
/// use ngsi_ld::{
///     http::{
///         ApiEndpoint,
///         operation::{Operation, UpdateEntityMap},
///     },
///     registration::{EntityMapFragment, EntityMapId},
/// };
/// use url::Url;
///
/// let endpoint = ApiEndpoint::builder()
///     .base_url(Url::parse("http://broker.test/ngsi-ld/v1/")?)
///     .build()?;
/// let id = EntityMapId::from(iri!("urn:ngsi-ld:EntityMap:1"));
/// let later = EntityMapFragment::new("2030-01-01T00:00:00Z".parse()?);
/// let request = UpdateEntityMap::builder()
///     .id(&id)
///     .fragment(&later)
///     .build()
///     .to_request(&endpoint)?;
/// assert_eq!(request.method(), "PATCH");
/// assert_eq!(
///     request.uri(),
///     "http://broker.test/ngsi-ld/v1/entityMaps/urn:ngsi-ld:EntityMap:1"
/// );
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, bon::Builder)]
#[non_exhaustive]
pub struct UpdateEntityMap<'a> {
    /// The entity map.
    pub id: &'a EntityMapId,
    /// The changes.
    pub fragment: &'a EntityMapFragment,
}

impl Sealed for UpdateEntityMap<'_> {}

impl Operation for UpdateEntityMap<'_> {
    type Outcome = ();

    fn decode(&self, _: &ResponseContext, response: Response<Bytes>) -> Result<(), ResponseError> {
        decode_no_content(response)
    }
}

impl BuildsRequest for UpdateEntityMap<'_> {
    fn scoped_request(&self, endpoint: &ApiEndpoint, scope: RequestScope<'_>) -> Result<Request<Bytes>, RequestError> {
        RequestParts::resource(Method::PATCH, ResourcePath::entity_map(self.id), QueryString::default())
            .with_body(self.fragment.to_object())
            .into_request(endpoint, scope)
    }

    /// The binding names the entity map (clause 5.14.2.3), so the body need not carry the `type` of its fragment.
    #[cfg(feature = "scripted")]
    fn implied_members(&self) -> &'static [&'static str] {
        &["type"]
    }
}
