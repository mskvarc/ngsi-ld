//! JSON literals in an NGSI-LD Value: the value object that holds one, and the members of an object that hold one
//! written bare.
//!
//! A JSON literal is JSON a JSON-LD processor keeps without interpreting it (W3C JSON-LD 1.1 section 4.2.2): when the
//! `@type` of a value object is `@json`, its `@value` "may contain any value, and is treated as a JSON literal"
//! (JSON-LD 1.1 API section 5.1.2 step 15.2), `null` at any depth among it, and neither expansion nor compaction reads
//! into it.
//!
//! Compaction writes a literal in one of two shapes. Under a term with no type mapping, such as `value`, it writes the
//! value object, its `@type` under the Core alias `type` and its `@value` as expanded (section 6.1.2, steps 12.2 and
//! 12.6). Under a term mapped to `@json` it writes the `@value` alone (sections 6.1.2 step 7 and 6.3.2 step 7), and
//! expansion wraps whatever such a member holds as a literal, `null` included (section 5.1.2 step 13.6). The Core
//! `@context` maps `json`, `previousJson`, `problemDetails` and `contextSourceExtras` to `@json` and takes absolute
//! precedence (NGSI-LD clause 5.5.7), so a member of an object Property value with one of those names holds a literal
//! written bare. A value object holding a literal may also carry a string `@index` and nothing else (section 5.1.2,
//! steps 13.4.10 and 15.1), which compaction keeps under a term with no index container (section 6.1.2 step 12.6): its
//! `@value` member holds the literal written bare.

use crate::model::{
    RawJson,
    keyword::{INDEX, JSON, TYPE, TYPE_TERM, VALUE},
    value::{json_term::is_json_literal_term, value_object_members},
};
use jstrict::{Object, Value as Json};

/// The literal `object` holds when it is the value object of a JSON literal, `@type` or `type` holding `@json` and
/// `@value`, in either order: its `@value`, as written. Any other object is given back.
pub(super) fn take_json_literal(mut object: Object) -> Result<RawJson, Object> {
    let position = match value_object_members(&object) {
        Some((datatype, _)) if datatype.as_str() == Some(JSON) => object.index_of(VALUE),
        Some(_) | None => None,
    };
    match position.and_then(|index| object.remove_at(index)) {
        Some(entry) => Ok(RawJson::from_json(entry.value)),
        None => Err(object),
    }
}

/// Writes the value object of the JSON literal `literal`, `{"@type": "@json", "@value": ...}`, `@type` first.
pub(super) fn json_literal_object(literal: &RawJson) -> Json {
    let mut object = Object::new();
    object.push(TYPE.into(), Json::from(JSON));
    object.push(VALUE.into(), literal.to_json());
    Json::Object(object)
}

/// Which members of an object hold a JSON literal written bare.
///
/// The reader of a [`Value`](crate::model::Value) reads such a member as the literal of whatever it holds, and the
/// writer writes a literal there bare, so both decide through this type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BareLiterals {
    /// The value object of a JSON literal that carries an `@index`: its `@value` holds the literal.
    IndexedLiteral,
    /// Any other object: a member named by a term the Core `@context` maps to `@json` holds a literal.
    CoreTerms,
}

impl BareLiterals {
    /// Where the object of `members` holds its bare literals. Each member is given as its name and the string it holds,
    /// `None` when it holds no string.
    ///
    /// The object is the value object of an indexed literal when its members are exactly the three of
    /// [`IndexedLiteralMember`], each once, in any order.
    pub(super) fn of<'a>(members: impl IntoIterator<Item = (&'a str, Option<&'a str>)>) -> BareLiterals {
        let mut members = members.into_iter().map(|(name, text)| IndexedLiteralMember::of(name, text));
        let (Some(Some(first)), Some(Some(second)), Some(Some(third)), None) = (members.next(), members.next(), members.next(), members.next()) else {
            return Self::CoreTerms;
        };
        if first != second && second != third && first != third {
            Self::IndexedLiteral
        } else {
            Self::CoreTerms
        }
    }

    /// Whether the member `name` holds a JSON literal written bare.
    pub(super) fn holds_bare_literal(self, name: &str) -> bool {
        match self {
            Self::IndexedLiteral => name == VALUE,
            Self::CoreTerms => is_json_literal_term(name),
        }
    }
}

/// A member of the value object of a JSON literal that carries an `@index`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IndexedLiteralMember {
    /// `@type` or `type`, holding `@json`.
    Datatype,
    /// `@value`, holding the literal.
    Literal,
    /// `@index`, holding a string (JSON-LD 1.1 API section 5.1.2 step 13.4.10).
    Index,
}

impl IndexedLiteralMember {
    /// The member that `name`, holding the string `text` or no string, is; `None` when it is none of them.
    fn of(name: &str, text: Option<&str>) -> Option<IndexedLiteralMember> {
        match name {
            TYPE | TYPE_TERM => (text == Some(JSON)).then_some(Self::Datatype),
            VALUE => Some(Self::Literal),
            INDEX => text.is_some().then_some(Self::Index),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::model::value::{
        json_literal::{BareLiterals, take_json_literal},
        string_object::plain_text,
    };
    use jstrict::{Object, Value as Json};
    use pretty_assertions::assert_eq;

    fn object(text: &str) -> Object {
        let Json::Object(object) = text.parse::<Json>().unwrap() else {
            panic!("expected an object: {text}")
        };
        object
    }

    fn bare_literals(text: &str) -> BareLiterals {
        let object = object(text);
        BareLiterals::of(object.entries().iter().map(|entry| (entry.key.as_str(), plain_text(&entry.value))))
    }

    #[test]
    fn the_value_object_of_a_json_literal_gives_its_value_as_written_in_either_order_and_spelling() {
        for (text, literal) in [
            (r#"{"@type":"@json","@value":{"a":null}}"#, r#"{"a":null}"#),
            (r#"{"@value":[1,null],"type":"@json"}"#, "[1,null]"),
            (r#"{"type":"@json","@value":null}"#, "null"),
            (
                r#"{"@value":{"t":{"type":"DateTime","@value":"x"}},"@type":"@json"}"#,
                r#"{"t":{"type":"DateTime","@value":"x"}}"#,
            ),
        ] {
            assert_eq!(take_json_literal(object(text)).map(|json| json.to_string()), Ok(literal.to_owned()), "{text}");
        }
    }

    #[test]
    fn any_other_object_is_given_back_as_it_was() {
        for text in [
            r#"{"@type":"DateTime","@value":"x"}"#,
            r#"{"@type":"@json","@value":1,"@index":"i"}"#,
            r#"{"@type":"@json","type":"@json","@value":1}"#,
            r#"{"@type":"@json"}"#,
            r#"{"@value":1}"#,
            r#"{"json":1}"#,
        ] {
            let given_back = take_json_literal(object(text)).unwrap_err();
            assert_eq!(Json::Object(given_back), text.parse::<Json>().unwrap(), "{text}");
        }
    }

    /// JSON-LD 1.1 API section 5.1.2 steps 13.4.10 and 15.1: beside `@type` `@json` and `@value`, a value object may
    /// hold only a string `@index`.
    #[test]
    fn only_the_value_of_an_indexed_literal_and_the_core_json_terms_hold_a_bare_literal() {
        for text in [
            r#"{"@type":"@json","@value":1,"@index":"i"}"#,
            r#"{"@index":"i","@value":null,"type":"@json"}"#,
            r#"{"@type":"@json","@value":1,"@index":{"@value":"i"}}"#,
            r#"{"@type":{"@value":"@json"},"@value":1,"@index":"i"}"#,
        ] {
            let bare = bare_literals(text);
            assert_eq!(bare, BareLiterals::IndexedLiteral, "{text}");
            assert!(bare.holds_bare_literal("@value"), "{text}");
            assert!(!bare.holds_bare_literal("@index"), "{text}");
        }
        for text in [
            r#"{"@type":"@json","@value":1,"@index":5}"#,
            r#"{"@type":"@json","@value":1,"other":"i"}"#,
            r#"{"@type":"DateTime","@value":1,"@index":"i"}"#,
            r#"{"@type":"@json","@value":1,"@value":"i"}"#,
            r#"{"@type":"@json","@value":1,"@index":"i","@language":"fr"}"#,
            r#"{"json":1,"b":2}"#,
        ] {
            let bare = bare_literals(text);
            assert_eq!(bare, BareLiterals::CoreTerms, "{text}");
            assert!(!bare.holds_bare_literal("@value"), "{text}");
        }
        for term in ["json", "previousJson", "problemDetails", "contextSourceExtras"] {
            assert!(BareLiterals::CoreTerms.holds_bare_literal(term), "{term}");
        }
        assert!(!BareLiterals::CoreTerms.holds_bare_literal("value"));
    }
}
