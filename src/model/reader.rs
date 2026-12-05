//! Reading the members every document shares: JSON objects, arrays, strings, booleans, numbers and counts,
//! tokens, timestamps, names, identifiers, URLs, scopes, durations, context source aliases, NGSI-LD Values,
//! geometries, members that hold one value or several, and `@context`s.
//!
//! Every reader of the crate goes through these. Each is generic over the error kind `K` of the document being
//! read, which holds a [`MemberError`].
//!
//! A string comes in two spellings, decided by the term of its member. A term the Core `@context` maps to `@id`,
//! `@vocab` or a datatype is always compacted to a bare string, read with [`string`] and the readers built on it. A
//! Core term with no type mapping (`unitCode`, `scope`, `q`, `status` and the like) may be compacted to a JSON-LD
//! value object, read with [`core_string`] and the readers named `core_` built on it.

use crate::model::{
    AttributeName,
    Context,
    ContextSourceAlias,
    DateTime,
    DocumentError,
    Duration,
    EntityTypeName,
    JsonType,
    MemberError,
    NameError,
    Number,
    OneOrMany,
    Scope,
    UriError,
    Value,
    geometry::Geometry,
    keyword::{DIRECTION, LANGUAGE, VALUE},
    one_or_many::one_or_many_from_json,
    written_url::WrittenUrl,
};
use jstrict::{Object, Value as Json};
use std::str::FromStr;

/// An error of `kind` at the top of the member being read.
fn error<K: From<MemberError>>(kind: MemberError) -> DocumentError<K> {
    DocumentError::top(K::from(kind))
}

/// The error of a member whose value is not of the JSON type `expected`.
fn wrong_shape<K: From<MemberError>>(member: &'static str, expected: JsonType) -> DocumentError<K> {
    error(MemberError::WrongShape { member, expected })
}

/// Parses JSON text.
pub(crate) fn parse_json<K: From<MemberError>>(text: &str) -> Result<Json, DocumentError<K>> {
    text.parse().map_err(|_| error(MemberError::NotJson))
}

/// Takes the members of an object.
pub(crate) fn object<K: From<MemberError>>(json: Json) -> Result<Object, DocumentError<K>> {
    match json {
        Json::Object(object) => Ok(object),
        Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Array(_) => Err(error(MemberError::NotAnObject)),
    }
}

/// Takes the elements of an array.
pub(crate) fn array<K: From<MemberError>>(json: Json) -> Result<Vec<Json>, DocumentError<K>> {
    match json {
        Json::Array(items) => Ok(items.into_vec()),
        Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Object(_) => Err(error(MemberError::NotAnArray)),
    }
}

/// Reads a string member: one whose term the Core `@context` maps to `@id`, `@vocab` or a datatype, which JSON-LD
/// compaction writes as a bare string, or a member of a document that is not compacted JSON-LD.
pub(crate) fn string<K: From<MemberError>>(json: Json, member: &'static str) -> Result<String, DocumentError<K>> {
    match json {
        Json::String(text) => Ok(text.into_string()),
        Json::Null | Json::Boolean(_) | Json::Number(_) | Json::Array(_) | Json::Object(_) => Err(wrong_shape(member, JsonType::String)),
    }
}

/// Reads a string member whose Core term has no type mapping: a JSON string, or a JSON-LD value object holding one.
///
/// A broker compacts what it answers against the `@context` of the request (NGSI-LD clause 5.5.7), where a user
/// context may set a default language or base direction. The Core `@context` sets neither and gives these terms
/// neither, so JSON-LD Value Compaction writes a string whose language or direction differs from those defaults as a
/// value object: `{"@value": ...}` when it is stored with neither, and with its `@language` or `@direction` beside the
/// `@value` when it is stored with one (JSON-LD 1.1 API section 6.3.2, steps 4, 5 and 10). Each such
/// member holds a String, a URI or a `DateTime`, or a geometry written as a string (clause 4.7.2), so the tag is no part
/// of the value: it is dropped, and the member is written back as the bare string.
///
/// Anything else is the wrong shape for the member, as it is for [`string`]: see [`core_text`].
pub(crate) fn core_string<K: From<MemberError>>(json: Json, member: &'static str) -> Result<String, DocumentError<K>> {
    match json {
        Json::String(text) => Ok(text.into_string()),
        other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::Array(_) | Json::Object(_)) => {
            core_text(&other).map(str::to_owned).ok_or_else(|| wrong_shape(member, JsonType::String))
        }
    }
}

/// The text [`core_string`] reads from `json`: a JSON string, or the `@value` of a value object whose members are
/// `@value`, holding a string, and optionally `@language` and `@direction`; `None` for anything else.
///
/// JSON-LD expansion takes any string as a language tag, warning only when it is not well-formed, and refuses a base
/// direction other than `ltr` and `rtl` (JSON-LD 1.1 API section 5.1.2, steps 13.4.8 and 13.4.9), so a value object
/// is read only with those. Compaction writes a value object with an `@type` whole, as a typed literal. It drops an
/// `@index` under a term whose container includes `@index`, such as `entityMap` (sections 6.1.2 step 12.5 and 6.3.2
/// step 10.1), so an `@index` it writes sits under a term with no such container and carries data a string member has
/// no place for. Such an object, or one with any other member, is no string.
pub(crate) fn core_text(json: &Json) -> Option<&str> {
    match json {
        Json::String(text) => Some(text.as_str()),
        Json::Object(object) => value_object_text(object),
        Json::Null | Json::Boolean(_) | Json::Number(_) | Json::Array(_) => None,
    }
}

/// `json` with a JSON-LD value object that [`core_text`] reads written as its string, and any other JSON as it is: the
/// value of a member whose Core term has no type mapping and which holds a string among other shapes.
pub(crate) fn bare_core_string(json: Json) -> Json {
    match json {
        Json::Object(object) => match value_object_text(&object).map(Json::from) {
            Some(text) => text,
            None => Json::Object(object),
        },
        other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Array(_)) => other,
    }
}

/// The `@value` of a value object [`core_text`] reads; `None` for any other object, such as one that repeats one of
/// these members.
fn value_object_text(object: &Object) -> Option<&str> {
    let member = |name| object.get_unique(name).ok();
    let text = member(VALUE)??.as_str()?;
    let language = member(LANGUAGE)?;
    let direction = member(DIRECTION)?;
    let tagged = usize::from(language.is_some()) + usize::from(direction.is_some());
    let well_formed = language.is_none_or(Json::is_string) && direction.is_none_or(|direction| matches!(direction.as_str(), Some("ltr" | "rtl")));
    (well_formed && object.len() == 1 + tagged).then_some(text)
}

/// Reads a boolean member.
pub(crate) fn boolean<K: From<MemberError>>(json: &Json, member: &'static str) -> Result<bool, DocumentError<K>> {
    match json {
        Json::Boolean(flag) => Ok(*flag),
        Json::Null | Json::Number(_) | Json::String(_) | Json::Array(_) | Json::Object(_) => Err(wrong_shape(member, JsonType::Boolean)),
    }
}

/// Reads a number member.
pub(crate) fn number<K: From<MemberError>>(json: Json, member: &'static str) -> Result<Number, DocumentError<K>> {
    match json {
        Json::Number(number) => Ok(Number::from_json(number)),
        Json::Null | Json::Boolean(_) | Json::String(_) | Json::Array(_) | Json::Object(_) => Err(wrong_shape(member, JsonType::Number)),
    }
}

/// Reads a count: a JSON number that is a whole number, zero or more.
pub(crate) fn count<K: From<MemberError>>(json: Json, member: &'static str) -> Result<u64, DocumentError<K>> {
    match json {
        Json::Number(number) => Number::from_json(number)
            .as_i64()
            .and_then(|count| u64::try_from(count).ok())
            .ok_or_else(|| wrong_shape(member, JsonType::Count)),
        Json::Null | Json::Boolean(_) | Json::String(_) | Json::Array(_) | Json::Object(_) => Err(wrong_shape(member, JsonType::Count)),
    }
}

/// Reads a member whose value is one of the tokens a specification lists, in a document that is not compacted
/// JSON-LD.
pub(crate) fn token<T: FromStr, K: From<MemberError>>(json: Json, member: &'static str) -> Result<T, DocumentError<K>> {
    token_text(string(json, member)?, member)
}

/// Reads a member whose value is one of the tokens the specification lists, under a Core term with no type mapping
/// (see [`core_string`]).
pub(crate) fn core_token<T: FromStr, K: From<MemberError>>(json: Json, member: &'static str) -> Result<T, DocumentError<K>> {
    token_text(core_string(json, member)?, member)
}

/// Reads the text of a token member.
fn token_text<T: FromStr, K: From<MemberError>>(found: String, member: &'static str) -> Result<T, DocumentError<K>> {
    found.parse().map_err(|_| error(MemberError::InvalidToken { member, found }))
}

/// Reads a member whose value is the one token the specification fixes, such as the `type` of a document that has
/// a single type.
pub(crate) fn fixed_token<K: From<MemberError>>(json: Json, member: &'static str, expected: &str) -> Result<(), DocumentError<K>> {
    let found = string(json, member)?;
    if found == expected {
        Ok(())
    } else {
        Err(error(MemberError::InvalidToken { member, found }))
    }
}

/// Reads a timestamp member, whose term the Core `@context` maps to `DateTime`.
pub(crate) fn date_time<K: From<MemberError>>(json: Json, member: &'static str) -> Result<DateTime, DocumentError<K>> {
    date_time_text(&string(json, member)?)
}

/// Reads a timestamp under a Core term with no type mapping (see [`core_string`]), such as the time of an item of a
/// `@list` member of a temporal representation.
pub(crate) fn core_date_time<K: From<MemberError>>(json: Json, member: &'static str) -> Result<DateTime, DocumentError<K>> {
    date_time_text(&core_string(json, member)?)
}

/// Reads the text of a timestamp.
fn date_time_text<K: From<MemberError>>(text: &str) -> Result<DateTime, DocumentError<K>> {
    text.parse().map_err(|source| error(MemberError::Temporal { source: Box::new(source) }))
}

/// Reads one name or term.
pub(crate) fn parsed<T: FromStr<Err = NameError>, K: From<MemberError>>(json: Json, member: &'static str) -> Result<T, DocumentError<K>> {
    name_text(&string(json, member)?)
}

/// Reads one name under a Core term with no type mapping (see [`core_string`]).
pub(crate) fn core_parsed<T: FromStr<Err = NameError>, K: From<MemberError>>(json: Json, member: &'static str) -> Result<T, DocumentError<K>> {
    name_text(&core_string(json, member)?)
}

/// Reads the text of a name or a term.
fn name_text<T: FromStr<Err = NameError>, K: From<MemberError>>(text: &str) -> Result<T, DocumentError<K>> {
    text.parse().map_err(|source| error(MemberError::Name { source }))
}

/// Reads a URI or an identifier wrapping one.
pub(crate) fn identifier<T: FromStr<Err = UriError>, K: From<MemberError>>(json: Json, member: &'static str) -> Result<T, DocumentError<K>> {
    identifier_text(&string(json, member)?)
}

/// Reads a URI or an identifier wrapping one under a Core term with no type mapping (see [`core_string`]).
pub(crate) fn core_identifier<T: FromStr<Err = UriError>, K: From<MemberError>>(json: Json, member: &'static str) -> Result<T, DocumentError<K>> {
    identifier_text(&core_string(json, member)?)
}

/// Reads a URI or an identifier wrapping one from text already taken out of the document: a member name, or a
/// string read in place.
pub(crate) fn identifier_text<T: FromStr<Err = UriError>, K: From<MemberError>>(text: &str) -> Result<T, DocumentError<K>> {
    text.parse().map_err(|source| error(MemberError::Identifier { source }))
}

/// Reads the name of the attribute written as the member `key`, placing an error under that member.
pub(crate) fn attribute_name<K: From<MemberError>>(key: &str) -> Result<AttributeName, DocumentError<K>> {
    key.parse().map_err(|source| error(MemberError::Name { source }).within(key))
}

/// Reads a URL member of a document that is not compacted JSON-LD.
pub(crate) fn url<K: From<MemberError>>(json: Json, member: &'static str) -> Result<url::Url, DocumentError<K>> {
    url_text(&string(json, member)?)
}

/// Reads a URL member under a Core term with no type mapping (see [`core_string`]), written back as the normalised URL
/// (`http://host:1026` as `http://host:1026/`).
pub(crate) fn core_written_url<K: From<MemberError>>(json: Json, member: &'static str) -> Result<WrittenUrl, DocumentError<K>> {
    url_text(&core_string(json, member)?).map(WrittenUrl::from)
}

/// Reads the text of a URL member.
fn url_text<K: From<MemberError>>(text: &str) -> Result<url::Url, DocumentError<K>> {
    text.parse().map_err(|source| error(MemberError::Url { source }))
}

/// Reads one scope, whose Core term `scope` has no type mapping (see [`core_string`]).
fn core_scope<K: From<MemberError>>(json: Json) -> Result<Scope, DocumentError<K>> {
    core_string(json, "scope")?.parse().map_err(|source| error(MemberError::Scope { source }))
}

/// Reads a member that is one value or a non-empty array of them, each read with `item`.
pub(crate) fn one_or_many<T, K: From<MemberError>>(
    json: Json,
    item: impl FnMut(Json) -> Result<T, DocumentError<K>>,
) -> Result<OneOrMany<T>, DocumentError<K>> {
    one_or_many_from_json(json, item, empty())
}

/// Reads an entity `type`: one entity type name or a non-empty array of them.
pub(crate) fn entity_types<K: From<MemberError>>(json: Json) -> Result<OneOrMany<EntityTypeName>, DocumentError<K>> {
    one_or_many(json, |item| parsed(item, "type"))
}

/// Reads a `scope`: one scope or a non-empty array of them (clause 4.18), each a Core string (see [`core_string`]).
pub(crate) fn core_scopes<K: From<MemberError>>(json: Json) -> Result<OneOrMany<Scope>, DocumentError<K>> {
    one_or_many(json, core_scope)
}

/// Reads an NGSI-LD Value (clause 3.1).
pub(crate) fn value<K: From<MemberError>>(json: Json) -> Result<Value, DocumentError<K>> {
    Value::from_json(json).map_err(|source| error(MemberError::Value { source }))
}

/// Reads a `GeoJSON` geometry (clause 4.7.1) under a Core term with no type mapping, whose geometry written as a
/// string (clause 4.7.2) may come as a value object (see [`core_string`]).
pub(crate) fn core_geometry<K: From<MemberError>>(json: &Json) -> Result<Geometry, DocumentError<K>> {
    Geometry::from_core_json(json).map_err(|source| error(MemberError::Geometry { source }))
}

/// Reads an ISO 8601 duration (clause 4.5.19.1) under a Core term with no type mapping (see [`core_string`]).
pub(crate) fn core_duration<K: From<MemberError>>(json: Json, member: &'static str) -> Result<Duration, DocumentError<K>> {
    core_string(json, member)?.parse().map_err(|source| error(MemberError::Duration { source }))
}

/// Reads a `contextSourceAlias`, an IETF RFC 7230 token (Tables 5.2.9-1 and 5.2.40-1), whose Core term has no type
/// mapping (see [`core_string`]).
pub(crate) fn core_context_source_alias<K: From<MemberError>>(json: Json) -> Result<ContextSourceAlias, DocumentError<K>> {
    core_string(json, "contextSourceAlias")?
        .parse()
        .map_err(|source| error(MemberError::ContextSourceAlias { source }))
}

/// Reads an `@context`.
pub(crate) fn context<K: From<MemberError>>(json: Json) -> Result<Context, DocumentError<K>> {
    Context::from_json(json).map_err(|source| error(MemberError::Context { source }))
}

/// Stores `value` in an optional slot, refusing a second occurrence of the member.
pub(crate) fn once<T, K: From<MemberError>>(slot: &mut Option<T>, member: &str, value: T) -> Result<(), DocumentError<K>> {
    if slot.is_some() {
        return Err(duplicate(member));
    }
    *slot = Some(value);
    Ok(())
}

/// Takes a required member, which the document must have carried.
pub(crate) fn required<T, K: From<MemberError>>(slot: Option<T>, member: &'static str) -> Result<T, DocumentError<K>> {
    slot.ok_or_else(|| error(MemberError::MissingMember { member }))
}

/// Places the error of reading the value of member `key` under that member.
pub(crate) fn within<T, K>(key: &str, read: Result<T, DocumentError<K>>) -> Result<T, DocumentError<K>> {
    read.map_err(|error| error.within(key))
}

/// The error for a list or text the specification forbids to be empty.
pub(crate) fn empty<K: From<MemberError>>() -> DocumentError<K> {
    error(MemberError::Empty)
}

/// The error for a member that appears twice, such as an attribute name given twice.
pub(crate) fn duplicate<K: From<MemberError>>(member: &str) -> DocumentError<K> {
    error(MemberError::DuplicateMember { member: member.to_owned() })
}

/// The error for a member the document does not define.
pub(crate) fn unexpected<K: From<MemberError>>(member: &str) -> DocumentError<K> {
    error(MemberError::UnexpectedMember { member: member.to_owned() })
}

#[cfg(test)]
mod tests;
