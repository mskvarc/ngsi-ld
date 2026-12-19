//! Delete Context Source Registration (NGSI-LD clauses 5.9.4 and 6.9.3.3).

use crate::{http::path::ResourcePath, registration::RegistrationId};

/// Deletes a registration.
///
/// Its request is `DELETE /csourceRegistrations/{registrationId}` (NGSI-LD clause 6.9.3.3).
///
/// The struct is `#[non_exhaustive]`: later versions of the specification add parameters to the operation.
///
/// ```
/// use iri_rs::iri;
/// use ngsi_ld::{
///     http::{
///         ApiEndpoint,
///         operation::{DeleteRegistration, Operation},
///     },
///     registration::RegistrationId,
/// };
/// use url::Url;
///
/// let endpoint = ApiEndpoint::builder()
///     .base_url(Url::parse("http://broker.test/ngsi-ld/v1/")?)
///     .build()?;
/// let id = RegistrationId::from(iri!("urn:ngsi-ld:ContextSourceRegistration:csr1a3456"));
/// let request = DeleteRegistration::builder()
///     .id(&id)
///     .build()
///     .to_request(&endpoint)?;
/// assert_eq!(request.method(), "DELETE");
/// assert_eq!(
///     request.uri(),
///     concat!(
///         "http://broker.test/ngsi-ld/v1/csourceRegistrations",
///         "/urn:ngsi-ld:ContextSourceRegistration:csr1a3456"
///     )
/// );
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, bon::Builder)]
#[non_exhaustive]
pub struct DeleteRegistration<'a> {
    /// The registration.
    pub id: &'a RegistrationId,
}

delete_resource!(DeleteRegistration => ResourcePath::registration);
