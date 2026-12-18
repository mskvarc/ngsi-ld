//! The values of a member of a node object: each read under the term of its key and written under the Core term the
//! member is named by (W3C JSON-LD 1.1 API sections 5.1.2 step 13 and 6.1.2 step 12).

use crate::{
    linked_data::core_spelling::{
        CoreSpelling,
        mapping::{Coercion, Mapping, Shape},
        names::{self, Expansion},
        scope::Position,
        value::Literal,
    },
    model::{DocumentError, MemberError},
};
use jsonld::syntax::Keyword;
use jstrict::{Object, Value as Json, object::Entry};

/// A member of a node object.
pub(super) struct Member<'a> {
    /// Its key, as written.
    pub(super) key: &'a str,
    /// Its name in the Core spelling.
    pub(super) name: &'a str,
    /// What the term of its key says of its values.
    pub(super) from: Mapping,
    /// What the Core term of its name says of them.
    pub(super) to: Mapping,
}

/// What an object is, by the keywords its keys expand to (section 5.1.2, steps 7, 13.4.11 and 15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ObjectKind {
    /// A value object: it holds `@value`.
    Value,
    /// A list object: it holds `@list`.
    List,
    /// A set object: it holds `@set`.
    Set,
    /// A node reference: an `@id`, maybe with an `@index`, and nothing else.
    Reference,
    /// A node object.
    Node,
}

impl CoreSpelling {
    /// The values of `member`, `value`, in the Core spelling.
    ///
    /// # Errors
    ///
    /// Returns [`MemberError::ContainerMismatch`] for values the container of the Core term cannot hold.
    pub(super) fn member(&self, value: Json, member: &Member<'_>, at: Position) -> Result<Json, DocumentError<MemberError>> {
        if member.from.coercion == Coercion::Json {
            return Ok(self.compact(Literal::Json(value, None), &member.to, at));
        }
        if member.from.shape == member.to.shape {
            self.grouped(value, member, at)
        } else {
            self.regroup(value, member, at)
        }
    }

    /// The values of a member whose term and Core term group them the same way: each in the Core spelling, grouped as
    /// written.
    fn grouped(&self, value: Json, member: &Member<'_>, at: Position) -> Result<Json, DocumentError<MemberError>> {
        let Json::Object(map) = value else {
            return self.item(value, member, at);
        };
        match member.from.shape {
            Shape::Plain | Shape::List | Shape::Graph => self.item(Json::Object(map), member, at),
            Shape::Language => Ok(Json::Object(
                map.into_iter()
                    .map(|Entry { key, value }| (self.map_key(key.as_str(), at, member.from.shape).into(), value))
                    .collect(),
            )),
            Shape::Index | Shape::Id | Shape::Type => map
                .into_iter()
                .map(|Entry { key, value }| {
                    let key = self.map_key(key.as_str(), at, member.from.shape);
                    self.item(value, member, at).map(|value| (key.as_str().into(), value))
                })
                .collect::<Result<Object, _>>()
                .map(Json::Object),
        }
    }

    /// A key of a map in the Core spelling: `@none` for a key that expands to it, an identifier as the IRI it expands
    /// to in an id map, a type as its Core term in a type map, and any other as written (steps 13.7.4, 13.8.3.1 and
    /// 13.8.3.7).
    pub(super) fn map_key(&self, key: &str, at: Position, shape: Shape) -> String {
        let context = self.read.context(at.read);
        if names::key(context, key) == Expansion::Keyword(Keyword::None) {
            return self.core.keyword(at.core, Keyword::None).to_owned();
        }
        match shape {
            Shape::Id => names::identifier(context, key).unwrap_or_else(|| key.to_owned()),
            Shape::Type => self.type_name(key, at).0,
            Shape::Plain | Shape::List | Shape::Language | Shape::Index | Shape::Graph => key.to_owned(),
        }
    }

    /// One value of `member`, or an array of values, in the Core spelling.
    pub(super) fn item(&self, json: Json, member: &Member<'_>, at: Position) -> Result<Json, DocumentError<MemberError>> {
        match json {
            Json::Null => Ok(Json::Null),
            scalar @ (Json::Boolean(_) | Json::Number(_) | Json::String(_)) => Ok(self.compact(self.scalar(scalar, &member.from, at), &member.to, at)),
            Json::Array(items) => items
                .into_iter()
                .enumerate()
                .map(|(index, item)| self.item(item, member, at).map_err(|error| error.at_index(index)))
                .collect::<Result<_, _>>()
                .map(Json::Array),
            Json::Object(object) => match self.kind(&object, at) {
                ObjectKind::Value => Ok(match self.value_object(object, at) {
                    Ok(literal) => self.compact(literal, &member.to, at),
                    Err(object) => Json::Object(object),
                }),
                ObjectKind::Reference => Ok(match self.reference(object, at) {
                    Ok(literal) => self.compact(literal, &member.to, at),
                    Err(object) => Json::Object(object),
                }),
                ObjectKind::List => self.list(object, member, at),
                ObjectKind::Set => self.set(object, member, at),
                ObjectKind::Node => self.node(object, at, Some(member)).map(Json::Object),
            },
        }
    }

    /// What `object` is, its keys read at `at`.
    pub(super) fn kind(&self, object: &Object, at: Position) -> ObjectKind {
        let context = self.read.context(at.read);
        let keywords: Vec<Expansion> = object.iter().map(|entry| names::key(context, entry.key.as_str())).collect();
        let holds = |keyword| keywords.contains(&Expansion::Keyword(keyword));
        if holds(Keyword::Value) {
            ObjectKind::Value
        } else if holds(Keyword::List) {
            ObjectKind::List
        } else if holds(Keyword::Set) {
            ObjectKind::Set
        } else if holds(Keyword::Id)
            && keywords
                .iter()
                .all(|expansion| matches!(expansion, Expansion::Keyword(Keyword::Id | Keyword::Index)))
            && keywords.len() <= 2
        {
            ObjectKind::Reference
        } else {
            ObjectKind::Node
        }
    }

    /// The items of the list object `object` and its `@index`, read at `at`, each in the Core spelling.
    pub(super) fn list_items(&self, object: Object, member: &Member<'_>, at: Position) -> Result<(Vec<Json>, Option<Json>), DocumentError<MemberError>> {
        let context = self.read.context(at.read);
        let mut items = Vec::new();
        let mut index = None;
        for Entry { key, value } in object {
            match names::key(context, key.as_str()) {
                Expansion::Keyword(Keyword::List | Keyword::Set) => {
                    let values = match value {
                        Json::Array(values) => values.into_vec(),
                        other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Object(_)) => vec![other],
                    };
                    for value in values {
                        items.push(self.item(value, member, at)?);
                    }
                }
                Expansion::Keyword(Keyword::Index) => index = Some(value),
                Expansion::Keyword(_) | Expansion::Iri(_) | Expansion::Other => {}
            }
        }
        Ok((items, index))
    }

    /// A list object in the Core spelling: its items alone under a Core term whose values form a list, the list object
    /// otherwise.
    fn list(&self, object: Object, member: &Member<'_>, at: Position) -> Result<Json, DocumentError<MemberError>> {
        let (items, index) = self.list_items(object, member, at)?;
        if member.to.shape == Shape::List && index.is_none() {
            return Ok(Json::Array(items.into_iter().collect()));
        }
        Ok(self.list_object(items, index, at))
    }

    /// A list object of `items`, with `index`, in the Core spelling.
    pub(super) fn list_object(&self, items: Vec<Json>, index: Option<Json>, at: Position) -> Json {
        let mut object = Object::new();
        object.push(self.core.keyword(at.core, Keyword::List).into(), Json::Array(items.into_iter().collect()));
        if let Some(index) = index {
            object.push(self.core.keyword(at.core, Keyword::Index).into(), index);
        }
        Json::Object(object)
    }

    /// A set object in the Core spelling: the array of its items.
    fn set(&self, object: Object, member: &Member<'_>, at: Position) -> Result<Json, DocumentError<MemberError>> {
        let (items, _) = self.list_items(object, member, at)?;
        Ok(Json::Array(items.into_iter().collect()))
    }
}
