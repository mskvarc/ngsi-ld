//! How a download of a remote context is answered.

use crate::{
    model::{APPLICATION_LD_JSON, LocalContext},
    scripted::{RemoteContextError, UncheckedAnswer, answer::encoded::EncodedAnswer},
};
use http::{HeaderName, HeaderValue, StatusCode};
use mediatype::MediaTypeBuf;
use std::time::Duration;

/// The answer to a download of a remote context: a context document, or an answer outside the specification, given at
/// once or [`delayed`](Self::delayed).
///
/// [`ContextAnswer::document`] answers with a JSON-LD context document, an object whose `@context` member is the
/// context (JSON-LD 1.1 API section 9.4), with 200 OK as `application/ld+json`. [`ContextAnswer::unchecked`] answers as
/// an [`UncheckedAnswer`] states, for a server that does not serve a context document: an HTML page, a redirection, a
/// missing document or a body that is not JSON. [`media_type`](Self::media_type) replaces the media type of the
/// `Content-Type`, as a server that serves a context as `application/json` does, and [`header`](Self::header) adds
/// header fields, such as the caching directives a broker honours when it keeps a downloaded context (RFC 9111 section
/// 5.2).
///
/// Every download is answered as scripted: a conditional request is not evaluated, so a 304 Not Modified is scripted
/// as an [`UncheckedAnswer`].
///
/// ```
/// use http::{HeaderValue, StatusCode, header};
/// use ngsi_ld::{
///     model::{APPLICATION_JSON, LocalContext},
///     scripted::{ContextAnswer, UncheckedAnswer},
/// };
/// use std::time::Duration;
///
/// let vehicle = LocalContext::parse(r#"{"@context": {"speed": "https://example.org/speed"}}"#)?;
/// let cached = ContextAnswer::document(&vehicle)
///     .media_type(APPLICATION_JSON)
///     .header(
///         header::CACHE_CONTROL,
///         HeaderValue::from_static("max-age=3600"),
///     );
/// let moved = ContextAnswer::unchecked(
///     UncheckedAnswer::builder()
///         .status(StatusCode::FOUND)
///         .header(
///             header::LOCATION,
///             HeaderValue::from_static("/v2/vehicle.jsonld"),
///         )
///         .build(),
/// );
/// let late = ContextAnswer::document(&vehicle).delayed(Duration::from_secs(3));
/// # let _ = (cached, moved, late);
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ContextAnswer {
    /// The answer, as it is sent.
    answer: UncheckedAnswer,
    /// How long a server waits before it gives the answer.
    delay: Duration,
}

impl ContextAnswer {
    /// Answers with `document` as the body, rendered as [`LocalContext::render`] writes it, with 200 OK, as
    /// `application/ld+json` and with no other header field.
    #[must_use]
    pub fn document(document: &LocalContext) -> ContextAnswer {
        ContextAnswer::unchecked(
            UncheckedAnswer::builder()
                .status(StatusCode::OK)
                .media_type(APPLICATION_LD_JSON)
                .body(document.render().to_string())
                .build(),
        )
    }

    /// Answers with `answer` as it is, unchecked against the specification.
    #[must_use]
    pub const fn unchecked(answer: UncheckedAnswer) -> ContextAnswer {
        ContextAnswer { answer, delay: Duration::ZERO }
    }

    /// The answer with `media_type` as the media type of its `Content-Type`, in place of the one it had.
    #[must_use]
    pub fn media_type(self, media_type: impl Into<MediaTypeBuf>) -> ContextAnswer {
        ContextAnswer {
            answer: self.answer.with_media_type(media_type.into()),
            ..self
        }
    }

    /// The answer with the header field `name: value` added, sent as it is after the `Content-Type` and the fields
    /// the answer had.
    #[must_use]
    pub fn header(self, name: HeaderName, value: HeaderValue) -> ContextAnswer {
        ContextAnswer {
            answer: self.answer.with_header(name, value),
            ..self
        }
    }

    /// The answer given once `delay` has passed since its request arrived, when a `Server` serves the remote contexts:
    /// a document that arrives late, or one a broker stops waiting for.
    /// [`RemoteContexts::respond`](crate::scripted::RemoteContexts::respond), and a client sending through the remote
    /// contexts as its transport, get it at once.
    ///
    /// A server waits on the timer of the Tokio runtime it runs on, which must have its timer enabled, as
    /// `#[tokio::main]` and `#[tokio::test]` do.
    #[must_use]
    pub const fn delayed(mut self, delay: Duration) -> ContextAnswer {
        self.delay = delay;
        self
    }

    /// The answer as it is sent.
    ///
    /// # Errors
    ///
    /// Returns [`RemoteContextError::Header`] when its media type is no field value.
    pub(super) fn encode(self) -> Result<EncodedAnswer, RemoteContextError> {
        self.answer
            .encode()
            .map(|answer| answer.with_delay(self.delay))
            .map_err(|name| RemoteContextError::Header { name })
    }
}
