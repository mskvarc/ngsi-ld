//! Answers outside the specification, for checking how a client copes with a broker that does not conform.

use crate::mock::answer::encoded::{EncodedAnswer, Unencodable};
use bytes::Bytes;
use http::{HeaderValue, StatusCode, header::CONTENT_TYPE};
use mediatype::MediaTypeBuf;

/// An answer given as it is: a status, a media type and a raw body.
///
/// It holds an answer a conformant broker never gives, such as a body that is not JSON. Nothing is added to it: no
/// `Link`, and no `Content-Type` without a media type.
///
/// ```
/// use http::{StatusCode, header};
/// use iri_rs::iri;
/// use mediatype::MediaTypeBuf;
/// use ngsi_ld::{
///     http::{
///         Endpoint,
///         ResponseContext,
///         operation::{DeleteEntity, Operation},
///     },
///     mock::{Answer, Expectation, Script, UncheckedAnswer},
///     model::EntityId,
/// };
/// use url::Url;
///
/// let id = EntityId::from(iri!("urn:ngsi-ld:Vehicle:A4567"));
/// let delete = DeleteEntity::builder().id(&id).build();
/// let garbled = UncheckedAnswer::builder()
///     .status(StatusCode::OK)
///     .media_type("text/plain".parse::<MediaTypeBuf>()?)
///     .body("x")
///     .build();
/// let script = Script::builder()
///     .endpoint(
///         Endpoint::builder()
///             .base_url(Url::parse("http://broker.test/ngsi-ld/v1/")?)
///             .build()?,
///     )
///     .expectation(Expectation::of(&delete).answer(Answer::unchecked(garbled)))
///     .build()?;
///
/// let request = delete.to_request(script.endpoint())?;
/// let response = script.respond(&request);
/// assert_eq!(response.headers()[header::CONTENT_TYPE], "text/plain");
/// assert!(response.headers().get(header::LINK).is_none());
/// assert!(
///     delete
///         .decode(&ResponseContext::new(&request), response)
///         .is_err()
/// );
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, bon::Builder)]
pub struct UncheckedAnswer {
    /// The status.
    status: StatusCode,
    /// The media type of the `Content-Type`; none sends no `Content-Type`.
    #[builder(into)]
    media_type: Option<MediaTypeBuf>,
    /// The body; empty by default.
    #[builder(into, default)]
    body: Bytes,
}

impl UncheckedAnswer {
    /// The status.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        self.status
    }

    /// The media type of the `Content-Type`, if it is sent.
    #[must_use]
    pub const fn media_type(&self) -> Option<&MediaTypeBuf> {
        self.media_type.as_ref()
    }

    /// The body.
    #[must_use]
    pub const fn body(&self) -> &Bytes {
        &self.body
    }

    /// The answer as it is sent.
    pub(crate) fn encode(&self) -> Result<EncodedAnswer, Unencodable> {
        // The answer owns its body; the bytes are shared, so the copy is a reference count.
        let answer = EncodedAnswer::empty(self.status).with_body(self.body.clone());
        match &self.media_type {
            Some(media_type) => {
                let line = HeaderValue::from_str(media_type.as_str()).map_err(|_| Unencodable::Header { name: CONTENT_TYPE })?;
                Ok(answer.with_lines(&CONTENT_TYPE, [&line]))
            }
            None => Ok(answer),
        }
    }
}
