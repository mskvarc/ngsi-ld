//! An answer written as the response it is sent as, before the request it answers is known.

use crate::{
    http::headers::{ContentType, Location, OptionalHeader},
    model::{NgsiLdMediaType, RawJson},
    scripted::answer::context::{Carriage, Compacted, Placement},
};
use bytes::Bytes;
use headers::Header;
use http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Response, StatusCode, Version, header::LOCATION};
use iri_rs::IriRefBuf;
use std::time::Duration;

/// Why an outcome cannot be written as an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unencodable {
    /// A header the answer cannot carry, because its value is not a field value.
    Header {
        /// The header.
        name: HeaderName,
    },
    /// A `FeatureCollection` one of whose Features carries an `@context` of its own (clause 4.5.16.3).
    FeatureContext,
}

/// An answer written as the response it is sent as, but for the `@context` of its body, which depends on the request
/// it answers.
#[derive(Debug, Clone)]
pub struct EncodedAnswer {
    /// The status.
    status: StatusCode,
    /// The HTTP version.
    version: Version,
    /// The headers.
    headers: HeaderMap,
    /// The body, before an `@context` is added to its documents.
    body: Bytes,
    /// How the answer carries the `@context` of its body.
    context: Carriage,
    /// How long a server waits before it gives the answer.
    delay: Duration,
}

impl EncodedAnswer {
    /// An answer with `status`, no header and no body.
    pub(crate) fn empty(status: StatusCode) -> EncodedAnswer {
        EncodedAnswer {
            status,
            version: Version::HTTP_11,
            headers: HeaderMap::new(),
            body: Bytes::new(),
            context: Carriage::Unlinked,
            delay: Duration::ZERO,
        }
    }

    /// The answer that is `response` as it is, with no `@context`.
    pub(crate) fn from_response(response: Response<Bytes>) -> EncodedAnswer {
        let (parts, body) = response.into_parts();
        EncodedAnswer {
            status: parts.status,
            version: parts.version,
            headers: parts.headers,
            body,
            context: Carriage::Unlinked,
            delay: Duration::ZERO,
        }
    }

    /// An answer with `status` whose body is `body` as `media_type`, with no `@context`.
    pub(crate) fn json(status: StatusCode, body: &RawJson, media_type: NgsiLdMediaType) -> EncodedAnswer {
        EncodedAnswer::empty(status)
            .with_body(Bytes::from(body.to_string()))
            .with_header(&ContentType::NgsiLd(media_type))
    }

    /// An answer with `status` whose body is `body`, whose terms are compacted with the `@context` the answer carries
    /// as [`Carriage`] says (clause 6.3.6).
    pub(crate) fn compacted(status: StatusCode, body: Compacted) -> EncodedAnswer {
        let mut answer = EncodedAnswer::json(status, body.json(), body.media_type());
        answer.context = body.carriage();
        answer
    }

    /// A 207 Multi-Status answer whose body is `result`, the result of a partial success, as `application/json` and
    /// with no `@context` (clause 6.3.6).
    pub(crate) fn multi_status(result: &RawJson) -> EncodedAnswer {
        EncodedAnswer::json(StatusCode::MULTI_STATUS, result, NgsiLdMediaType::Json)
    }

    /// The answer with `body` as its body.
    pub(crate) fn with_body(mut self, body: Bytes) -> EncodedAnswer {
        self.body = body;
        self
    }

    /// The answer given once `delay` has passed, when a server gives it.
    pub(crate) const fn with_delay(mut self, delay: Duration) -> EncodedAnswer {
        self.delay = delay;
        self
    }

    /// The answer with `version` as its HTTP version.
    pub(crate) const fn with_version(mut self, version: Version) -> EncodedAnswer {
        self.version = version;
        self
    }

    /// The answer with `headers` as its headers, replacing those it had.
    pub(crate) fn with_headers(mut self, headers: HeaderMap) -> EncodedAnswer {
        self.headers = headers;
        self
    }

    /// The answer with the field lines of the typed header `header` added.
    pub(crate) fn with_header<H: Header>(mut self, header: &H) -> EncodedAnswer {
        let mut lines = Vec::new();
        header.encode(&mut lines);
        for line in lines {
            self.headers.append(H::name(), line);
        }
        self
    }

    /// The answer with the field lines `lines` of the header `name` added, as they are.
    pub(crate) fn with_lines<'l>(mut self, name: &HeaderName, lines: impl IntoIterator<Item = &'l HeaderValue>) -> EncodedAnswer {
        append_lines(&mut self.headers, name, lines);
        self
    }

    /// The answer with the header `H` as a response holds it: nothing when it is absent, the lines read when it is
    /// malformed, so it is read back malformed.
    pub(crate) fn with_optional<H: Header>(self, header: &OptionalHeader<H>) -> EncodedAnswer {
        match header {
            OptionalHeader::Absent => self,
            OptionalHeader::Valid(header) => self.with_header(header),
            OptionalHeader::Malformed(lines) => self.with_lines(H::name(), lines),
        }
    }

    /// The answer with the `Location` of a created resource (clause 6.3.2), written as a response holds it.
    pub(crate) fn with_location(self, location: &OptionalHeader<IriRefBuf>) -> Result<EncodedAnswer, Unencodable> {
        Ok(match location {
            OptionalHeader::Absent => self,
            OptionalHeader::Valid(target) => {
                // The header owns its target, and the outcome keeps its own.
                let location = Location::try_new(target.clone()).map_err(|_| Unencodable::Header { name: LOCATION })?;
                self.with_header(&location)
            }
            OptionalHeader::Malformed(lines) => self.with_lines(&LOCATION, lines),
        })
    }

    /// The status.
    pub(crate) const fn status(&self) -> StatusCode {
        self.status
    }

    /// How long a server waits before it gives the answer.
    pub(crate) const fn delay(&self) -> Duration {
        self.delay
    }

    /// The response to `request`, with the `@context` of its body where `request` asks for it: by its `Accept` for
    /// documents, and by its `Prefer` for a `GeoJSON` body (clauses 6.3.4 and 6.3.6).
    pub(crate) fn respond_to(&self, request: &Request<Bytes>) -> Response<Bytes> {
        self.respond_with(request, self.context.placement_asked_by(request))
    }

    /// The response to `request`, with the `@context` of its body carried as [`Carriage`] says, in `placement` when
    /// the body can carry it either way. The response to a HEAD request has the status and headers of the answer and
    /// no body (RFC 9110 section 9.3.2).
    pub(crate) fn respond_with(&self, request: &Request<Bytes>, placement: Placement) -> Response<Bytes> {
        // The script answers every matching request from the same answer, so each response takes a copy.
        let mut headers = self.headers.clone();
        let body = self.context.carry(request, placement, &mut headers).unwrap_or_else(|| {
            // Each response owns its body; the body is shared bytes, so its copy is a reference count.
            self.body.clone()
        });
        let mut response = Response::new(if request.method() == Method::HEAD { Bytes::new() } else { body });
        *response.status_mut() = self.status;
        *response.version_mut() = self.version;
        *response.headers_mut() = headers;
        response
    }
}

/// Adds the field lines `lines` of the header `name` to `headers`, as they are.
fn append_lines<'l>(headers: &mut HeaderMap, name: &HeaderName, lines: impl IntoIterator<Item = &'l HeaderValue>) {
    for line in lines {
        // The map owns its lines; a header value is shared bytes, so its copy is a reference count.
        headers.append(name, line.clone());
    }
}
