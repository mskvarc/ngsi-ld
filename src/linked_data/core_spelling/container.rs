//! Values regrouped from the container of the term of a member to the container of its Core term: read out of a list,
//! a language map, an index, id or type map or a graph container as expansion reads them, and grouped as compaction
//! groups them (W3C JSON-LD 1.1 API sections 5.1.2 steps 13.7 to 13.11 and 6.1.2 step 12.8).

use crate::{
    linked_data::core_spelling::{
        CoreSpelling,
        mapping::Shape,
        member::{Member, ObjectKind},
        names::{self, Expansion},
        scope::Position,
        value::Literal,
    },
    model::{DocumentError, MemberError},
};
use jsonld::syntax::Keyword;
use jstrict::{Object, Value as Json, object::Entry};

/// One value of a member, between the container it is read from and the one it is written in.
enum Item {
    /// A value in the Core spelling, and the index a map gave it.
    Value(Json, Option<String>),
    /// A list, its items in the Core spelling, and the `@index` written with it.
    List(Vec<Json>, Option<Json>),
    /// A string of a language map, and its language; `None` under `@none`.
    Text(String, Option<String>),
}

/// The error of values the container of the Core term cannot hold.
const fn mismatch() -> DocumentError<MemberError> {
    DocumentError::top(MemberError::ContainerMismatch)
}

/// The values of `json`: the items of an array, or `json` alone.
fn values(json: Json) -> Vec<Json> {
    match json {
        Json::Array(values) => values.into_vec(),
        other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Object(_)) => vec![other],
    }
}

impl CoreSpelling {
    /// The values of a member whose term and Core term group them in different containers, regrouped.
    ///
    /// # Errors
    ///
    /// Returns [`MemberError::ContainerMismatch`] for values the container of the Core term cannot hold.
    pub(super) fn regroup(&self, value: Json, member: &Member<'_>, at: Position) -> Result<Json, DocumentError<MemberError>> {
        let items = match member.from.shape {
            Shape::Plain => self.plain_items(value, member, at)?,
            Shape::List => vec![self.list_item(value, member, at)?],
            Shape::Language => self.language_items(value, at)?,
            Shape::Index | Shape::Id | Shape::Type => self.map_items(value, member, at)?,
            Shape::Graph => values(value)
                .into_iter()
                .map(|graph| self.item(graph, member, at).map(|graph| Item::Value(self.graph(graph, at), None)))
                .collect::<Result<_, _>>()?,
        };
        self.group(items, member, at)
    }

    /// The values of a member read as written: each, a list object among them.
    fn plain_items(&self, value: Json, member: &Member<'_>, at: Position) -> Result<Vec<Item>, DocumentError<MemberError>> {
        values(value)
            .into_iter()
            .map(|value| match value {
                Json::Object(object) if self.kind(&object, at) == ObjectKind::List => {
                    self.list_items(object, member, at).map(|(items, index)| Item::List(items, index))
                }
                other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Array(_) | Json::Object(_)) => {
                    self.item(other, member, at).map(|json| Item::Value(json, None))
                }
            })
            .collect()
    }

    /// The list a member whose values form one holds: its array, its list object, or its one value.
    fn list_item(&self, value: Json, member: &Member<'_>, at: Position) -> Result<Item, DocumentError<MemberError>> {
        match value {
            Json::Object(object) if self.kind(&object, at) == ObjectKind::List => {
                self.list_items(object, member, at).map(|(items, index)| Item::List(items, index))
            }
            other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Array(_) | Json::Object(_)) => values(other)
                .into_iter()
                .map(|item| self.item(item, member, at))
                .collect::<Result<_, _>>()
                .map(|items| Item::List(items, None)),
        }
    }

    /// The strings of a language map, each with its language (step 13.7).
    fn language_items(&self, value: Json, at: Position) -> Result<Vec<Item>, DocumentError<MemberError>> {
        let Json::Object(map) = value else {
            return Err(mismatch());
        };
        let none = self.core.keyword(at.core, Keyword::None);
        let mut items = Vec::new();
        for Entry { key, value } in map {
            let language = self.map_key(key.as_str(), at, Shape::Language);
            let language = (language != none).then_some(language);
            for text in values(value) {
                match text {
                    Json::String(text) => items.push(Item::Text(text.into_string(), language.clone())),
                    Json::Null => {}
                    Json::Boolean(_) | Json::Number(_) | Json::Array(_) | Json::Object(_) => return Err(mismatch().within(key.as_str())),
                }
            }
        }
        Ok(items)
    }

    /// The values of an index, id or type map, each with what its key says of it (steps 13.8 and 13.9).
    fn map_items(&self, value: Json, member: &Member<'_>, at: Position) -> Result<Vec<Item>, DocumentError<MemberError>> {
        let Json::Object(map) = value else {
            return Err(mismatch());
        };
        let none = self.core.keyword(at.core, Keyword::None).to_owned();
        let mut items = Vec::new();
        for Entry { key, value } in map {
            let key = self.map_key(key.as_str(), at, member.from.shape);
            let key = (key != none).then_some(key);
            for value in values(value) {
                let json = self.item(value, member, at).map_err(|error| error.within(key.as_deref().unwrap_or(&none)))?;
                items.push(self.keyed(json, key.clone(), member, at));
            }
        }
        Ok(items)
    }

    /// A value of an index, id or type map, given what the key of the map says of it: its index, its `@id`, or one of
    /// its types.
    fn keyed(&self, json: Json, key: Option<String>, member: &Member<'_>, at: Position) -> Item {
        let Some(key) = key else {
            return Item::Value(json, None);
        };
        let keyword = match (member.from.shape, &member.from.index) {
            (Shape::Index, Some(property)) => self.read_name(property, at),
            (Shape::Id, _) => self.core.keyword(at.core, Keyword::Id).to_owned(),
            (Shape::Type, _) => self.core.keyword(at.core, Keyword::Type).to_owned(),
            (Shape::Index, None) | (Shape::Plain | Shape::List | Shape::Language | Shape::Graph, _) => return Item::Value(json, Some(key)),
        };
        match json {
            Json::Object(mut object) => {
                object.push(keyword.into(), Json::from(key));
                Item::Value(Json::Object(object), None)
            }
            other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Array(_)) => Item::Value(other, Some(key)),
        }
    }

    /// The name of the member a property-valued index names, in the Core spelling.
    fn read_name(&self, property: &str, at: Position) -> String {
        match names::key(self.read.context(at.read), property) {
            Expansion::Iri(iri) => self.core.term(at.core, &iri).unwrap_or(property).to_owned(),
            Expansion::Keyword(keyword) => self.core.keyword(at.core, keyword).to_owned(),
            Expansion::Other => property.to_owned(),
        }
    }

    /// A graph object holding `graph`, in the Core spelling.
    fn graph(&self, graph: Json, at: Position) -> Json {
        let mut object = Object::new();
        object.push(self.core.keyword(at.core, Keyword::Graph).into(), graph);
        Json::Object(object)
    }

    /// `items` grouped in the container of the Core term.
    fn group(&self, items: Vec<Item>, member: &Member<'_>, at: Position) -> Result<Json, DocumentError<MemberError>> {
        match member.to.shape {
            Shape::Plain => Ok(one_or_array(items.into_iter().map(|item| self.plain(item, member, at)).collect())),
            Shape::List => match <[Item; 1]>::try_from(items) {
                Ok([Item::List(items, None)]) => Ok(Json::Array(items.into_iter().collect())),
                Ok(_) | Err(_) => Err(mismatch()),
            },
            Shape::Language => {
                let none = self.core.keyword(at.core, Keyword::None);
                let entries = items
                    .into_iter()
                    .map(|item| match item {
                        Item::Text(text, language) => Ok((language.unwrap_or_else(|| none.to_owned()), Json::from(text))),
                        Item::Value(Json::String(text), None) => Ok((none.to_owned(), Json::String(text))),
                        Item::Value(Json::Object(object), None) => self.tagged(object, at).ok_or_else(mismatch),
                        Item::Value(..) | Item::List(..) => Err(mismatch()),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(map(entries))
            }
            Shape::Index | Shape::Id | Shape::Type => Ok(map(items.into_iter().map(|item| self.map_entry(item, member, at)).collect())),
            Shape::Graph => items
                .into_iter()
                .map(|item| match item {
                    Item::Value(Json::Object(object), None) => self.graph_contents(object, at).ok_or_else(mismatch),
                    Item::Value(..) | Item::List(..) | Item::Text(..) => Err(mismatch()),
                })
                .collect::<Result<Vec<_>, _>>()
                .map(one_or_array),
        }
    }

    /// An item written as one value: a value with its index, a list object, or a string of a language map.
    fn plain(&self, item: Item, member: &Member<'_>, at: Position) -> Json {
        match item {
            Item::Value(json, index) => self.with_index(json, index, at),
            Item::List(items, index) => self.list_object(items, index, at),
            Item::Text(text, language) => self.compact(Literal::tagged(text, language), &member.to, at),
        }
    }

    /// `json` with the index a map gave it, written as its `@index`.
    fn with_index(&self, json: Json, index: Option<String>, at: Position) -> Json {
        let Some(index) = index else {
            return json;
        };
        let key = self.core.keyword(at.core, Keyword::Index);
        match json {
            Json::Object(mut object) => {
                object.push(key.into(), Json::from(index));
                Json::Object(object)
            }
            other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Array(_)) => {
                let mut object = Object::new();
                object.push(self.core.keyword(at.core, Keyword::Value).into(), other);
                object.push(key.into(), Json::from(index));
                Json::Object(object)
            }
        }
    }

    /// The key and the value of an item in an index, id or type map of the Core term.
    fn map_entry(&self, item: Item, member: &Member<'_>, at: Position) -> (String, Json) {
        let none = self.core.keyword(at.core, Keyword::None).to_owned();
        let keyed_by = match member.to.shape {
            Shape::Id => Some(Keyword::Id),
            Shape::Type => Some(Keyword::Type),
            Shape::Plain | Shape::List | Shape::Language | Shape::Index | Shape::Graph => None,
        };
        match (item, keyed_by) {
            (Item::Value(Json::Object(object), None), Some(keyword)) => self.take(object, keyword, at, none),
            (Item::Value(json, index), None) => (index.unwrap_or(none), json),
            (Item::List(items, index), None | Some(_)) => (none, self.list_object(items, index, at)),
            (item @ (Item::Value(..) | Item::Text(..)), None | Some(_)) => (none, self.plain(item, member, at)),
        }
    }

    /// `object` without the member `keyword` names, under the string it holds as the key, or under `@none`.
    fn take(&self, object: Object, keyword: Keyword, at: Position, none: String) -> (String, Json) {
        let name = self.core.keyword(at.core, keyword);
        let mut key = None;
        let mut rest = Object::new();
        for Entry { key: member, value } in object {
            match value {
                Json::String(text) if key.is_none() && member.as_str() == name => key = Some(text.into_string()),
                other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Array(_) | Json::Object(_)) => {
                    rest.push(member, other);
                }
            }
        }
        (key.unwrap_or(none), Json::Object(rest))
    }

    /// The language and the string of a language-tagged string, from its value object in the Core spelling.
    fn tagged(&self, object: Object, at: Position) -> Option<(String, Json)> {
        let value_key = self.core.keyword(at.core, Keyword::Value);
        let language_key = self.core.keyword(at.core, Keyword::Language);
        let mut text = None;
        let mut language = None;
        for Entry { key, value } in object {
            if key.as_str() == value_key && value.is_string() && text.is_none() {
                text = Some(value);
            } else if key.as_str() == language_key && language.is_none() {
                language = Some(value.as_str()?.to_owned());
            } else {
                return None;
            }
        }
        Some((language?, text?))
    }

    /// What a graph object holds, from the graph object in the Core spelling.
    fn graph_contents(&self, object: Object, at: Position) -> Option<Json> {
        let graph = self.core.keyword(at.core, Keyword::Graph);
        let [entry] = <[Entry; 1]>::try_from(object.into_iter().collect::<Vec<_>>()).ok()?;
        (entry.key.as_str() == graph).then_some(entry.value)
    }
}

/// `values` as one value when there is one, as an array otherwise.
fn one_or_array(mut values: Vec<Json>) -> Json {
    match values.pop() {
        Some(value) if values.is_empty() => value,
        Some(value) => {
            values.push(value);
            Json::Array(values.into_iter().collect())
        }
        None => Json::Array(values.into_iter().collect()),
    }
}

/// A map of `entries`, the values under one key gathered in an array.
fn map(entries: Vec<(String, Json)>) -> Json {
    let mut keys: Vec<String> = Vec::new();
    let mut values: Vec<Vec<Json>> = Vec::new();
    for (key, value) in entries {
        if let Some(slot) = keys.iter().position(|existing| *existing == key).and_then(|position| values.get_mut(position)) {
            slot.push(value);
        } else {
            keys.push(key);
            values.push(vec![value]);
        }
    }
    Json::Object(
        keys.into_iter()
            .zip(values)
            .map(|(key, values)| (key.as_str().into(), one_or_array(values)))
            .collect(),
    )
}
