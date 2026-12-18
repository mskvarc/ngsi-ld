//! The Core spelling of a compacted document: the spelling every reader of the crate reads (NGSI-LD clause 5.5.7).
//!
//! A broker compacts what it answers against the `@context` of the request. JSON-LD compaction names a member with the
//! term the active context gives its IRI, the shortest when there are several, so an alias a user `@context` defines
//! for a keyword or for the IRI of a Core term takes the place of the Core term. It writes a string bare or as a value
//! object against the default language and base direction in force, and writes each value as the type, language and
//! container mappings of its term decide (W3C JSON-LD 1.1 API sections 6.1.2, 6.2.2 and 6.3.2). The readers read the
//! members and values the Core `@context` names and writes.
//!
//! Spelling a document in the Core spelling reads each member and value as JSON-LD expansion reads it under the active
//! context of the document (section 5.1.2), and writes it as compaction under the Core `@context` writes it:
//!
//! - a member whose key expands to a keyword is named by the term the Core `@context` gives that keyword (`id`,
//!   `type`), or by the keyword; one whose key expands to the IRI of a Core term is named by that term; any other keeps
//!   its key;
//! - an `@type` value, and the value of a member whose term maps to `@vocab`, that expands to the IRI of a Core term is
//!   written as that term, and an `@id` value as the IRI it expands to;
//! - a value is converted from what the term of its key says of it to what the Core term says: a string under a type
//!   mapping becomes a typed value or a node reference, a string becomes a language-tagged string under a language
//!   mapping or a default language, and each is written bare where the Core term's mappings allow it;
//! - values grouped in a container are regrouped in the container of the Core term;
//! - the members of a nesting member are members of the object that holds it, and a reverse property is written under
//!   `@reverse`;
//! - the scoped contexts of the Core `@context` apply where expansion and compaction apply them.
//!
//! The structure the document gives its values is kept: the order of members, arrays nested in arrays, and `null`,
//! which the readers judge. An `@context` member is kept as written wherever it stands: the active context the
//! document is spelled from decides how it is read.

use crate::{
    linked_data::{
        ProcessingError,
        RemoteContextLoader,
        core_context::CoreContextLoader,
        core_spelling::scope::{Position, Scopes},
    },
    model::{DocumentError, MemberError},
};
use iri_rs::IriBuf;
use jsonld::BlankIdBuf;
use jstrict::Value as Json;

mod container;
mod mapping;
mod member;
mod names;
mod node;
mod scope;
mod value;

/// The contexts a document is read and written under: the active context it was compacted against, and the Core
/// `@context` alone, each with the scoped contexts its terms lead to.
pub(crate) struct CoreSpelling {
    /// The active context the document was compacted against.
    read: Scopes,
    /// The Core `@context`.
    core: Scopes,
}

impl CoreSpelling {
    /// The spelling of documents compacted against `read`, written as `core`, the Core `@context` alone, writes them;
    /// the scoped contexts both lead to are processed with `loader`.
    ///
    /// # Errors
    ///
    /// Returns [`ProcessingError`] when a scoped context does not process.
    pub(crate) async fn build<L: RemoteContextLoader>(
        read: &jsonld::Context<IriBuf, BlankIdBuf>,
        core: &jsonld::Context<IriBuf, BlankIdBuf>,
        loader: &CoreContextLoader<'_, L>,
    ) -> Result<CoreSpelling, ProcessingError<L::Error>> {
        Ok(CoreSpelling {
            // Clone, twice: the spelling keeps the contexts it reads and writes under, and the active context keeps its
            // own; a processed context shares its definitions between clones.
            read: Scopes::build(read.clone(), loader).await?,
            core: Scopes::build(core.clone(), loader).await?,
        })
    }

    /// `json`, a document compacted against the active context, in the Core spelling: a node object, or an array of
    /// them.
    ///
    /// # Errors
    ///
    /// Returns [`MemberError::ContainerMismatch`] for values the Core term a member stands for cannot hold, and
    /// [`MemberError::NotAnObject`] for a nesting member that holds something other than an object.
    pub(crate) fn spell(&self, json: Json) -> Result<Json, DocumentError<MemberError>> {
        match json {
            Json::Object(object) => self.node(object, Position::ROOT, None).map(Json::Object),
            Json::Array(items) => items
                .into_iter()
                .enumerate()
                .map(|(index, item)| match item {
                    Json::Object(object) => self.node(object, Position::ROOT, None).map(Json::Object).map_err(|error| error.at_index(index)),
                    other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Array(_)) => Ok(other),
                })
                .collect::<Result<_, _>>()
                .map(Json::Array),
            other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_)) => Ok(other),
        }
    }
}

#[cfg(test)]
mod tests;
