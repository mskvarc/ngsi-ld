//! The spelling the documents of a response or a notification are read in.
//!
//! The readers read members and values as the Core `@context` spells them. A broker compacts what it answers against
//! the `@context` of the request (NGSI-LD clause 5.5.7), and a user `@context` may spell the same members and values
//! otherwise: through keyword aliases, other terms for the same IRIs, a default language or base direction, or type
//! and container mappings. A [`Respelling`] turns such a document into the Core spelling before it is read.

#[cfg(any(feature = "mqtt", feature = "notification-receiver"))]
use crate::model::reader::parse_json;
use crate::model::{DocumentError, MemberError};
use jstrict::Value as Json;
use std::{fmt, sync::Arc};

/// Rewrites a document compacted under one `@context` into the spelling of the Core `@context`.
pub(crate) trait Respelling: fmt::Debug + Send + Sync {
    /// `json`, compacted under the respelling's context, in the Core spelling.
    ///
    /// # Errors
    ///
    /// Returns [`MemberError::ContainerMismatch`] for values the Core term a member stands for cannot hold, and
    /// [`MemberError::NotAnObject`] for a nesting member that holds something other than an object.
    fn respell(&self, json: Json) -> Result<Json, DocumentError<MemberError>>;
}

/// How documents are read: as written, in the Core spelling, or through a respelling.
#[derive(Debug, Clone, Default)]
pub(crate) struct ReadingContext(Option<Arc<dyn Respelling>>);

impl ReadingContext {
    /// Documents read through `respelling`.
    #[cfg(feature = "linked-data")]
    pub(crate) fn new(respelling: Arc<dyn Respelling>) -> ReadingContext {
        ReadingContext(Some(respelling))
    }

    /// `json` in the spelling the readers read.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Respelling::respell`], as a document error of kind `K`.
    pub(crate) fn document<K: From<MemberError>>(&self, json: Json) -> Result<Json, DocumentError<K>> {
        match &self.0 {
            Some(respelling) => respelling.respell(json).map_err(|error| error.map_kind(K::from)),
            None => Ok(json),
        }
    }

    /// Reads the JSON text `text` with `read`, in the spelling the readers read.
    ///
    /// # Errors
    ///
    /// Returns [`MemberError::NotJson`] when `text` is not JSON, the errors of [`ReadingContext::document`], and those
    /// of `read`.
    #[cfg(any(feature = "mqtt", feature = "notification-receiver"))]
    pub(crate) fn read<N, K: From<MemberError>>(&self, text: &str, read: impl FnOnce(Json) -> Result<N, DocumentError<K>>) -> Result<N, DocumentError<K>> {
        parse_json(text).and_then(|json| self.document(json)).and_then(read)
    }
}
