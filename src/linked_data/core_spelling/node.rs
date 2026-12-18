//! Node objects: each member named and its values written in the Core spelling, under the contexts in force in the
//! node (W3C JSON-LD 1.1 API section 5.1.2, steps 7 to 14).

use crate::{
    linked_data::core_spelling::{
        CoreSpelling,
        mapping::Mapping,
        member::{Member, ObjectKind},
        names::{self, Expansion},
        scope::Position,
    },
    model::{DocumentError, MemberError, keyword::CONTEXT},
};
use jsonld::syntax::Keyword;
use jstrict::{Object, Value as Json, object::Entry};

/// Where a node object stands: the scopes its members are read and written in, and those its `@type` values are,
/// before the scoped contexts of its types apply (steps 10 and 11).
#[derive(Debug, Clone, Copy)]
struct NodePosition {
    /// The scopes of the members.
    members: Position,
    /// The scopes of the `@type` values.
    types: Position,
}

impl CoreSpelling {
    /// The node object `object`, the value of `member` when it has one, in the Core spelling.
    ///
    /// # Errors
    ///
    /// Returns the error of a member whose values the Core spelling cannot write, under the key of that member.
    pub(super) fn node(&self, object: Object, at: Position, member: Option<&Member<'_>>) -> Result<Object, DocumentError<MemberError>> {
        let at = self.entered(&object, at, member);
        let mut spelled = Object::new();
        for Entry { key, value } in object {
            self.entry(key.as_str(), value, at, &mut spelled)?;
        }
        Ok(spelled)
    }

    /// The scopes in force in `object`: a scope that does not propagate is left for a node object that is no node
    /// reference (step 7), the scoped context of the member it is the value of applies (step 8), then those of its
    /// types, in the order of their spellings (step 11).
    fn entered(&self, object: &Object, at: Position, member: Option<&Member<'_>>) -> NodePosition {
        let mut at = at;
        if self.kind(object, at) != ObjectKind::Reference {
            at = Position {
                read: self.read.nested_node(at.read),
                core: self.core.nested_node(at.core),
            };
        }
        if let Some(member) = member {
            at = Position {
                read: self.read.property(at.read, member.key),
                core: self.core.property(at.core, member.name),
            };
        }
        let types = at;
        let context = self.read.context(at.read);
        let mut written = Vec::new();
        for entry in object {
            if names::key(context, entry.key.as_str()) == Expansion::Keyword(Keyword::Type) {
                match &entry.value {
                    Json::String(text) => written.push(text.as_str()),
                    Json::Array(items) => written.extend(items.iter().filter_map(Json::as_str)),
                    Json::Null | Json::Boolean(_) | Json::Number(_) | Json::Object(_) => {}
                }
            }
        }
        let mut spelled: Vec<String> = written.iter().map(|text| self.type_name(text, types).0).collect();
        written.sort_unstable();
        spelled.sort_unstable();
        for text in written {
            at.read = self.read.typed(at.read, text);
        }
        for name in &spelled {
            at.core = self.core.typed(at.core, name);
        }
        NodePosition { members: at, types }
    }

    /// Writes the member `key`, holding `value`, in the Core spelling into `spelled`.
    fn entry(&self, key: &str, value: Json, at: NodePosition, spelled: &mut Object) -> Result<(), DocumentError<MemberError>> {
        if key == CONTEXT {
            spelled.push(key.into(), value);
            return Ok(());
        }
        match names::key(self.read.context(at.members.read), key) {
            Expansion::Keyword(keyword) => self.keyword_entry(keyword, key, value, at, spelled),
            Expansion::Iri(iri) => self.property_entry(key, &iri, value, at.members, spelled),
            Expansion::Other => {
                spelled.push(key.into(), value);
                Ok(())
            }
        }
    }

    /// Writes a member whose key expands to the IRI `iri`, named by the Core term of the IRI or by its key, and under
    /// `@reverse` when its term is a reverse property.
    fn property_entry(&self, key: &str, iri: &str, value: Json, at: Position, spelled: &mut Object) -> Result<(), DocumentError<MemberError>> {
        let read = self.read.context(at.read);
        let name = self.core.term(at.core, iri).unwrap_or(key);
        let member = Member {
            key,
            name,
            from: Mapping::of(read, key),
            to: Mapping::of(self.core.context(at.core), name),
        };
        let value = self.member(value, &member, at).map_err(|error| error.within(key))?;
        if read.get(key).is_some_and(|definition| definition.reverse_property()) {
            let mut reverse = Object::new();
            reverse.push(name.into(), value);
            spelled.push(self.core.keyword(at.core, Keyword::Reverse).into(), Json::Object(reverse));
        } else {
            spelled.push(name.into(), value);
        }
        Ok(())
    }

    /// Writes a member whose key expands to `keyword`, under the term the Core `@context` writes the keyword as.
    fn keyword_entry(&self, keyword: Keyword, key: &str, value: Json, at: NodePosition, spelled: &mut Object) -> Result<(), DocumentError<MemberError>> {
        let name = self.core.keyword(at.members.core, keyword);
        let value = match keyword {
            Keyword::Id => self.identifiers(value, at.members),
            Keyword::Type => self.types(value, at.types),
            Keyword::Nest => return self.nested(value, at, spelled).map_err(|error| error.within(key)),
            Keyword::Reverse => self.reverse(value, at.members).map_err(|error| error.within(key))?,
            Keyword::Graph | Keyword::Included => self.nodes(value, at.members).map_err(|error| error.within(key))?,
            Keyword::Base
            | Keyword::Container
            | Keyword::Context
            | Keyword::Direction
            | Keyword::Import
            | Keyword::Index
            | Keyword::Json
            | Keyword::Language
            | Keyword::List
            | Keyword::None
            | Keyword::Prefix
            | Keyword::Propagate
            | Keyword::Protected
            | Keyword::Set
            | Keyword::Value
            | Keyword::Version
            | Keyword::Vocab => value,
        };
        spelled.push(name.into(), value);
        Ok(())
    }

    /// The `@id` of a node, as the IRI it expands to when it expands to one (step 13.4.3).
    fn identifiers(&self, value: Json, at: Position) -> Json {
        match value {
            Json::String(text) => names::identifier(self.read.context(at.read), &text).map_or(Json::String(text), Json::from),
            other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::Array(_) | Json::Object(_)) => other,
        }
    }

    /// The `@type` values of a node, each as its Core term when it expands to the IRI of one (step 13.4.4).
    fn types(&self, value: Json, at: Position) -> Json {
        match value {
            Json::String(text) => Json::from(self.type_name(&text, at).0),
            Json::Array(items) => Json::Array(items.into_iter().map(|item| self.types(item, at)).collect()),
            other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::Object(_)) => other,
        }
    }

    /// Writes the members of the nesting member `value`, an object or an array of objects, as members of the node
    /// that holds it (step 14).
    fn nested(&self, value: Json, at: NodePosition, spelled: &mut Object) -> Result<(), DocumentError<MemberError>> {
        match value {
            Json::Object(nested) => {
                for Entry { key, value } in nested {
                    self.entry(key.as_str(), value, at, spelled)?;
                }
                Ok(())
            }
            Json::Array(items) => items
                .into_iter()
                .enumerate()
                .try_for_each(|(index, item)| self.nested(item, at, spelled).map_err(|error| error.at_index(index))),
            Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) => Err(DocumentError::top(MemberError::NotAnObject)),
        }
    }

    /// The `@reverse` member of a node: an object of reverse properties, each named and written in the Core spelling
    /// (step 13.4.13).
    fn reverse(&self, value: Json, at: Position) -> Result<Json, DocumentError<MemberError>> {
        let Json::Object(properties) = value else {
            return Ok(value);
        };
        let mut spelled = Object::new();
        for Entry { key, value } in properties {
            match names::key(self.read.context(at.read), key.as_str()) {
                Expansion::Iri(iri) => self.property_entry(key.as_str(), &iri, value, at, &mut spelled)?,
                Expansion::Keyword(_) | Expansion::Other => {
                    spelled.push(key, value);
                }
            }
        }
        Ok(Json::Object(spelled))
    }

    /// The node objects of an `@graph` or `@included` member, each in the Core spelling.
    fn nodes(&self, value: Json, at: Position) -> Result<Json, DocumentError<MemberError>> {
        match value {
            Json::Object(object) => self.node(object, at, None).map(Json::Object),
            Json::Array(items) => items
                .into_iter()
                .enumerate()
                .map(|(index, item)| self.nodes(item, at).map_err(|error| error.at_index(index)))
                .collect::<Result<_, _>>()
                .map(Json::Array),
            other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_)) => Ok(other),
        }
    }
}
