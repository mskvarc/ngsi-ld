//! The NGSI-LD Value (NGSI-LD clause 3.1): the data a Property holds.
//!
//! Clause 3.1 defines a Value as a JSON value, a JSON-LD typed value or a JSON-LD structured value, a language-tagged
//! string among them. Any JSON (RFC 8259) is a Value but `null`, which clauses 4.5.0 and 5.2.1 exclude because JSON-LD
//! expansion drops it. The same clauses give the JSON literal `{"@type": "@json", "@value": null}` for a value that
//! must be `null`: JSON-LD expands no JSON literal, so it keeps any JSON, `null` at any depth among it, as written,
//! which [`Value::JsonLiteral`] models. Clause C.6 writes typed values (a `Date` or `DateTime` Property value) as
//! JSON-LD value objects, `{"@type": "DateTime", "@value": "2018-12-04T12:00:00Z"}`, which [`Value::Typed`] models.
//!
//! A broker compacts what it answers against the `@context` of the request (clause 5.5.7). The Core `@context` gives
//! `value` no type mapping, so under a user `@context` with a default language or base direction, JSON-LD Value
//! Compaction writes a string as a value object (JSON-LD 1.1 API section 6.3.2, steps 4, 5 and 10): `{"@value": "x"}`
//! for a string stored with neither, which is the string `"x"`, and with its `@language` or `@direction` beside the
//! `@value` for a string stored with one, which [`Value::TaggedString`] models. A Property value that is a JSON object
//! is a node object, whose members are compacted the same way, as are the items of an array, at any depth. A member
//! named by a term the Core `@context` maps to `@json`, such as `json`, holds a JSON literal, which compaction writes
//! bare: it reads as the [`Value::JsonLiteral`] of whatever it holds.

use crate::model::{
    CoreDatatype,
    Date,
    DateTime,
    NotFinite,
    Number,
    RawJson,
    TaggedString,
    Time,
    TypedValue,
    keyword::{TYPE, TYPE_TERM, VALUE},
    nesting::grow,
    value::{
        json_literal::{BareLiterals, json_literal_object, take_json_literal},
        string_object::{StringObject, plain_text},
    },
};
use indexmap::IndexMap;
use jstrict::{Object, Print, Value as Json, object::Entry};
use std::fmt::{self, Display};

mod json_literal;
mod json_term;
pub(super) mod number;
pub(super) mod patch;
pub(crate) mod positive_number;
pub(crate) mod string_object;
pub(super) mod tagged_string;
pub(super) mod typed_value;
mod walk;

/// Why JSON data is not an NGSI-LD Value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
#[non_exhaustive]
pub enum ValueError {
    /// The data contains a JSON `null` outside a JSON literal, which clauses 4.5.0 and 5.2.1 exclude.
    #[error("a value cannot contain null")]
    Null,
    /// An object repeats a member name.
    #[error("an object repeats a member name")]
    DuplicateMember,
}

/// An NGSI-LD Value.
///
/// NGSI-LD clause 3.1.
///
/// Objects keep their member order. Everything that converts into a JSON value without loss converts into a
/// `Value` with `From`; floating-point numbers, which may be NaN, go through [`Number::try_from`]. A JSON literal is
/// built from the [`RawJson`] it holds with [`Value::JsonLiteral`].
///
/// ```
/// use ngsi_ld::model::{DateTime, TaggedString, Value};
///
/// assert_eq!(Value::from("Mercedes"), Value::Text("Mercedes".to_owned()));
/// assert_eq!(
///     Value::from(vec![300, 300, 120, 6]).to_string(),
///     "[300,300,120,6]"
/// );
/// let observed: DateTime = "2018-12-04T12:00:00Z".parse()?;
/// assert_eq!(
///     Value::from(observed).to_string(),
///     r#"{"@type":"DateTime","@value":"2018-12-04T12:00:00Z"}"#
/// );
/// assert_eq!(
///     Value::from(TaggedString::new("Ninja", "en".parse()?)).to_string(),
///     r#"{"@value":"Ninja","@language":"en"}"#
/// );
/// assert_eq!(
///     Value::JsonLiteral(r#"{"paid": null}"#.parse()?).to_string(),
///     r#"{"@type":"@json","@value":{"paid":null}}"#
/// );
/// # Ok::<(), anyhow::Error>(())
/// ```
///
/// The enum is exhaustive, so a caller matches it without a wildcard: RFC 8259 closes the JSON types, and beside them a
/// Value is one of three JSON-LD value objects, the typed value and the language-tagged string of clause 3.1 and the
/// JSON literal of clause 4.5.0. A form a later version of the specification adds is a new variant, and a breaking
/// change.
///
/// A value nests as deep as the document that carries it, so cloning, comparing, debug-printing and dropping it run
/// on a stack that grows with the depth. Because the type implements `Drop`, a caller takes a member out of an
/// array or object by borrowing it, not by destructuring the value.
// `Debug`, `Clone` and `PartialEq` are written out in the `walk` submodule, next to `Drop`.
#[derive(Eq, derive_more::From, derive_more::IsVariant)]
pub enum Value {
    /// `true` or `false`.
    #[from(bool)]
    Boolean(bool),
    /// A number.
    #[from(Number)]
    Number(Number),
    /// A string. A value object holding a string with neither a language nor a base direction, `{"@value": "x"}`, is
    /// this string, and is written as the bare string.
    #[from(String, &str)]
    Text(String),
    /// An ordered array.
    #[from(skip)]
    Array(Vec<Value>),
    /// An object. Member names are free-form user data, so they are plain strings; their order is kept.
    ///
    /// An object holding `@value` that none of the other variants models is read as the object written: one whose
    /// `@value` is not a string and which holds no `@type`, such as `{"@value": 5}`, one with any member besides
    /// `@value`, `@language` and `@direction`, such as `@index`, and one whose `@language` is no well-formed language
    /// tag or whose `@direction` is neither `ltr` nor `rtl`. Value Compaction writes a value object whose `@value` is
    /// not a string as that bare value (JSON-LD 1.1 API section 6.3.2, step 9), so `{"@value": 5}` is no form a broker
    /// answers with.
    ///
    /// A JSON literal is written bare in two kinds of member, which read as the [`Value::JsonLiteral`] of whatever
    /// they hold: a member named by a term the Core `@context` maps to `@json` (`json`, `previousJson`,
    /// `problemDetails` and `contextSourceExtras`), which JSON-LD expansion wraps as a literal whatever its value
    /// (JSON-LD 1.1 API section 5.1.2 step 13.6), and the `@value` of the value object of a literal that carries an
    /// `@index`, `{"@type": "@json", "@value": ..., "@index": ...}` (section 5.1.2 step 15.1). A
    /// [`Value::JsonLiteral`] in either kind of member is written bare, and any other value there as itself, so an object a
    /// caller builds equals the one read from what it writes only when it holds a `JsonLiteral` in each such member.
    #[from(IndexMap<String, Value>)]
    Object(IndexMap<String, Value>),
    /// A JSON-LD typed value, `{"@type": ..., "@value": ...}` (clause C.6). It is also read with the term `type` in
    /// place of `@type`, the spelling of a response (clause 4.4), and always written with `@type`.
    ///
    /// A value object that names a core datatype with an `@value` that is no lexical form of it (clause 4.6.3), such
    /// as `{"@type": "Date", "@value": "2024-1-1"}`, is read as the [`Value::Object`] of its two members as written,
    /// and written back as given. It is an ill-typed literal, which JSON-LD keeps and to which RDF associates no value
    /// (RDF 1.1 Concepts section 3.3), and no clause has a broker refuse one.
    #[from(TypedValue)]
    Typed(TypedValue),
    /// A language-tagged string (clause 3.1), `{"@value": ..., "@language": ...}`, which may also carry a base
    /// direction, `@direction`, or carry one alone (W3C JSON-LD 1.1 section 4.2.4.1). It is read from a value object in
    /// any member order and written with `@value` first.
    #[from(TaggedString)]
    TaggedString(TaggedString),
    /// A JSON literal, `{"@type": "@json", "@value": ...}` (clauses 4.5.0 and 5.2.1), holding its `@value` as written.
    ///
    /// JSON-LD treats the `@value` of a literal as JSON it does not interpret, whatever it is (JSON-LD 1.1 API section
    /// 5.1.2 step 15.2), and keeps a `null` inside it (W3C JSON-LD 1.1 section 4.2.2). So the literal holds any JSON,
    /// `null` at any depth among it, and nothing inside it is read as a Value: a value object inside is the JSON
    /// written, with its members' names and order. The JSON null literal, `{"@type": "@json", "@value": null}`, is the
    /// literal of [`RawJson::null`], for which [`Value::is_json_null`] holds. A bare `null` is no Value, since JSON-LD
    /// expansion drops it.
    ///
    /// Like a typed value, it is read from an object of exactly `@type`, or the term `type` (clause 4.4), holding
    /// `@json`, and `@value`, in either order, and always written `{"@type": "@json", "@value": ...}`, `@type` first.
    /// Inside an object it may also be written bare (see [`Value::Object`]).
    #[from(skip)]
    JsonLiteral(RawJson),
}

/// Generates the `From` conversions from the clause 4.6.3 types into their typed values. No derive writes a
/// timestamp as a JSON-LD value object.
macro_rules! value_from_temporal {
    ($($temporal:ident),+) => {$(
        impl From<$temporal> for Value {
            fn from(value: $temporal) -> Self {
                Self::Typed(TypedValue::of_core(CoreDatatype::$temporal, value.to_string()))
            }
        }
    )+};
}

value_from_temporal!(DateTime, Date, Time);

/// Generates `From` for the Rust integer types through [`Number`]; no derive converts a primitive into a variant
/// through another type.
macro_rules! value_from_integers {
    ($($integer:ty),+) => {$(
        impl From<$integer> for Value {
            fn from(value: $integer) -> Self {
                Self::Number(Number::from(value))
            }
        }
    )+};
}

value_from_integers!(u8, i8, u16, i16, u32, i32, u64, i64);

// No derive converts every element.
impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(values: Vec<T>) -> Self {
        Self::Array(values.into_iter().map(Into::into).collect())
    }
}

// No derive converts every element.
impl<T: Into<Value>, const N: usize> From<[T; N]> for Value {
    fn from(values: [T; N]) -> Self {
        Self::Array(values.into_iter().map(Into::into).collect())
    }
}

/// Fails on NaN and the infinities, which JSON cannot write.
impl TryFrom<f64> for Value {
    type Error = NotFinite;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Number::try_from(value).map(Self::Number)
    }
}

impl Value {
    /// Whether the value is the JSON null literal, `{"@type": "@json", "@value": null}` (clause 4.5.0): a
    /// [`Value::JsonLiteral`] holding JSON `null`.
    ///
    /// ```
    /// use ngsi_ld::model::{RawJson, Value};
    ///
    /// assert!(Value::JsonLiteral(RawJson::null()).is_json_null());
    /// assert!(!Value::JsonLiteral(r#"{"a": null}"#.parse()?).is_json_null());
    /// assert!(!Value::from("null").is_json_null());
    /// # Ok::<(), anyhow::Error>(())
    /// ```
    #[must_use]
    pub const fn is_json_null(&self) -> bool {
        matches!(self, Self::JsonLiteral(literal) if literal.is_null())
    }

    /// Reads a value of a compacted JSON-LD document: the `value` of a Property and every other member that holds an
    /// NGSI-LD Value. Every level of nesting passes through here, so each one is read on a stack that grows with the
    /// depth (see [`grow`]).
    ///
    /// # Errors
    ///
    /// Returns [`ValueError`] when the tree contains `null` outside a JSON literal or an object repeats a member.
    pub(crate) fn from_json(json: Json) -> Result<Self, ValueError> {
        grow(|| match json {
            Json::Null => Err(ValueError::Null),
            Json::Boolean(boolean) => Ok(Self::Boolean(boolean)),
            Json::Number(number) => Ok(Self::Number(Number::from_json(number))),
            Json::String(text) => Ok(Self::Text(text.into_string())),
            Json::Array(items) => items.into_iter().map(Self::from_json).collect::<Result<_, _>>().map(Self::Array),
            Json::Object(object) => Self::from_json_object(object),
        })
    }

    /// Reads an object, recognising a JSON literal, a JSON-LD typed value and a value object holding a string; any
    /// other object, an ill-typed value object among them, is read member by member as written.
    fn from_json_object(object: Object) -> Result<Self, ValueError> {
        let object = match take_json_literal(object) {
            Ok(literal) => return Ok(Self::JsonLiteral(literal)),
            Err(object) => object,
        };
        if let Some((datatype, literal)) = value_object_members(&object)
            && let Some(typed) = TypedValue::from_members(datatype, literal)
        {
            return Ok(Self::Typed(typed));
        }
        if let Some(string) = StringObject::read(&object)
            && let Some(value) = Self::from_string_object(string)
        {
            return Ok(value);
        }
        Self::members(object)
    }

    /// The value a value object holding a string is: the plain string when it carries neither a language nor a base
    /// direction, the tagged string otherwise; `None` when its language is no well-formed tag.
    fn from_string_object(string: StringObject<'_>) -> Option<Self> {
        match string.plain() {
            Some(text) => Some(Self::Text(text.to_owned())),
            None => TaggedString::from_object(string).map(Self::TaggedString),
        }
    }

    /// Reads the members of an object one by one. A member that holds a JSON literal written bare (see
    /// [`BareLiterals`]) is the literal of whatever it holds, read as written. The bare positions are decided on the
    /// strings the members read as, which is what the writer decides on.
    fn members(object: Object) -> Result<Self, ValueError> {
        let bare = BareLiterals::of(object.entries().iter().map(|entry| (entry.key.as_str(), plain_text(&entry.value))));
        let mut members = IndexMap::with_capacity(object.len());
        for Entry { key, value } in object {
            let value = if bare.holds_bare_literal(key.as_str()) {
                Self::JsonLiteral(RawJson::from_json(value))
            } else {
                Self::from_json(value)?
            };
            if members.insert(key.into_string(), value).is_some() {
                return Err(ValueError::DuplicateMember);
            }
        }
        Ok(Self::Object(members))
    }

    /// Writes the value as a JSON tree, each level on a stack that grows with the depth (see [`grow`]).
    pub(crate) fn to_json(&self) -> Json {
        grow(|| match self {
            Self::Boolean(boolean) => Json::Boolean(*boolean),
            Self::Number(number) => number.to_json(),
            Self::Text(text) => Json::from(text.as_str()),
            Self::Array(items) => Json::Array(items.iter().map(Self::to_json).collect()),
            Self::Object(members) => object_json(members),
            Self::Typed(typed) => typed.to_json(),
            Self::TaggedString(tagged) => tagged.to_json(),
            Self::JsonLiteral(literal) => json_literal_object(literal),
        })
    }

    /// Writes the value as the member `name` of an object whose bare JSON literals `bare` places: a
    /// [`Value::JsonLiteral`] in a member that holds one bare is written as the JSON it holds.
    fn member_json(&self, bare: BareLiterals, name: &str) -> Json {
        match self {
            Self::JsonLiteral(literal) if bare.holds_bare_literal(name) => literal.to_json(),
            Self::Boolean(_)
            | Self::Number(_)
            | Self::Text(_)
            | Self::Array(_)
            | Self::Object(_)
            | Self::Typed(_)
            | Self::TaggedString(_)
            | Self::JsonLiteral(_) => self.to_json(),
        }
    }

    /// The string the value is; `None` for any other value.
    const fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text.as_str()),
            Self::Boolean(_) | Self::Number(_) | Self::Array(_) | Self::Object(_) | Self::Typed(_) | Self::TaggedString(_) | Self::JsonLiteral(_) => None,
        }
    }
}

/// Writes an object member by member, each JSON literal in a member that holds one written bare (see
/// [`BareLiterals`]) as the JSON it holds.
fn object_json(members: &IndexMap<String, Value>) -> Json {
    let bare = BareLiterals::of(members.iter().map(|(name, value)| (name.as_str(), value.text())));
    Json::Object(
        members
            .iter()
            .map(|(name, value)| (name.as_str().into(), value.member_json(bare, name)))
            .collect::<Object>(),
    )
}

/// The datatype and the `@value` of an object that holds exactly those two members, in either order; `None` for any
/// other object, whose member names are free-form user data.
///
/// The datatype is read under `@type` or under `type`, the term the core `@context` maps to `@type`. Clause 4.4 lets a
/// request use either and a response only the term, so a response holds the JSON null literal as
/// `{"type": "@json", "@value": null}`. An object that holds `@value` is a value object, never an attribute, whose
/// value member is `value`.
fn value_object_members(object: &Object) -> Option<(&Json, &Json)> {
    let [first, second] = object.entries() else {
        return None;
    };
    match (first.key.as_str(), second.key.as_str()) {
        (TYPE | TYPE_TERM, VALUE) => Some((&first.value, &second.value)),
        (VALUE, TYPE | TYPE_TERM) => Some((&second.value, &first.value)),
        _ => None,
    }
}

// The text form is the compact JSON form, which only exists once the value is turned into a JSON tree.
impl Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Display::fmt(&self.to_json().compact_print(), f)
    }
}

#[cfg(test)]
mod tests;
