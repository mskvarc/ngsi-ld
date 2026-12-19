//! Answers outside the specification, for checking how a client copes with a broker that does not conform, and how a
//! broker or a client copes with a server that serves no context document where a remote context is referenced.

use crate::scripted::answer::encoded::EncodedAnswer;
use bytes::Bytes;
use http::{HeaderName, HeaderValue, StatusCode, header::CONTENT_TYPE};
use mediatype::MediaTypeBuf;

/// An answer given as it is: a status, a media type, header fields and a raw body.
///
/// It holds an answer a conformant broker never gives, such as a body that is not JSON, or one the typed answers do not
/// write, such as a `Link` to the next page whose target is relative (IETF RFC 8288 section 3.1), which a client
/// resolves against the URI of its request. Nothing is added to it: no `Link`, and no `Content-Type` without a media
/// type.
///
/// ```
/// use http::{HeaderValue, StatusCode, header};
/// use iri_rs::iri;
/// use mediatype::MediaTypeBuf;
/// use ngsi_ld::{
///     http::{
///         ApiEndpoint,
///         ResponseContext,
///         operation::{DeleteEntity, Operation},
///     },
///     model::EntityId,
///     scripted::{Answer, Expectation, Script, UncheckedAnswer},
/// };
/// use url::Url;
///
/// let id = EntityId::from(iri!("urn:ngsi-ld:Vehicle:A4567"));
/// let delete = DeleteEntity::builder().id(&id).build();
/// let garbled = UncheckedAnswer::builder()
///     .status(StatusCode::OK)
///     .media_type("text/plain".parse::<MediaTypeBuf>()?)
///     .header(header::RETRY_AFTER, HeaderValue::from_static("5"))
///     .body("x")
///     .build();
/// let script = Script::builder()
///     .endpoint(
///         ApiEndpoint::builder()
///             .base_url(Url::parse("http://broker.test/ngsi-ld/v1/")?)
///             .build()?,
///     )
///     .expectation(Expectation::of(&delete).answer(Answer::unchecked(garbled)))
///     .build()?;
///
/// let request = delete.to_request(script.endpoint())?;
/// let response = script.respond(&request);
/// assert_eq!(response.headers()[header::CONTENT_TYPE], "text/plain");
/// assert_eq!(response.headers()[header::RETRY_AFTER], "5");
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
    /// The header fields sent after the `Content-Type`, in the order they were added; none by default.
    #[builder(field)]
    headers: Vec<(HeaderName, HeaderValue)>,
    /// The status.
    status: StatusCode,
    /// The media type of the `Content-Type`; none sends no `Content-Type`.
    #[builder(into)]
    media_type: Option<MediaTypeBuf>,
    /// The body; empty by default.
    #[builder(into, default)]
    body: Bytes,
}

impl<S: unchecked_answer_builder::State> UncheckedAnswerBuilder<S> {
    /// Adds the header field `name: value`, sent as it is after the `Content-Type` and the fields added before it.
    pub fn header(mut self, name: HeaderName, value: HeaderValue) -> Self {
        self.headers.push((name, value));
        self
    }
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

    /// The header fields sent after the `Content-Type`, in the order they were added.
    #[must_use]
    pub fn headers(&self) -> &[(HeaderName, HeaderValue)] {
        &self.headers
    }

    /// The body.
    #[must_use]
    pub const fn body(&self) -> &Bytes {
        &self.body
    }

    /// The answer with `media_type` as the media type of its `Content-Type`.
    pub(in crate::scripted) fn with_media_type(mut self, media_type: MediaTypeBuf) -> UncheckedAnswer {
        self.media_type = Some(media_type);
        self
    }

    /// The answer with the header field `name: value` added after the fields it has.
    pub(in crate::scripted) fn with_header(mut self, name: HeaderName, value: HeaderValue) -> UncheckedAnswer {
        self.headers.push((name, value));
        self
    }

    /// The answer as it is sent, or the name of its `Content-Type` when the media type is no field value.
    pub(in crate::scripted) fn encode(&self) -> Result<EncodedAnswer, HeaderName> {
        // The answer owns its body; the bytes are shared, so the copy is a reference count.
        let answer = EncodedAnswer::empty(self.status).with_body(self.body.clone());
        let answer = match &self.media_type {
            Some(media_type) => {
                let line = HeaderValue::from_str(media_type.as_str()).map_err(|_| CONTENT_TYPE)?;
                answer.with_lines(&CONTENT_TYPE, [&line])
            }
            None => answer,
        };
        Ok(self.headers.iter().fold(answer, |answer, (name, value)| answer.with_lines(name, [value])))
    }
}
