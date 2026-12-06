//! The JSON-LD value object holding a string, `{"@value": ...}` with an optional `@language` and `@direction`: the
//! form JSON-LD Value Compaction writes a string in when its language or base direction differs from the defaults in
//! effect for its term (JSON-LD 1.1 API section 6.3.2, steps 4, 5 and 10). Core strings and NGSI-LD Values read it
//! with the rules here.

use crate::model::{
    BaseDirection,
    keyword::{DIRECTION, LANGUAGE, VALUE},
};
use jstrict::{Object, Value as Json};

/// The members of a JSON-LD value object holding a string, as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StringObject<'a> {
    /// The `@value`.
    pub(crate) text: &'a str,
    /// The `@language`: any string, as JSON-LD expansion takes it.
    pub(crate) language: Option<&'a str>,
    /// The `@direction`.
    pub(crate) direction: Option<BaseDirection>,
}

impl<'a> StringObject<'a> {
    /// Reads `object` as a value object whose members are `@value`, holding a string, and optionally `@language` and
    /// `@direction`; `None` for any other object.
    ///
    /// JSON-LD expansion takes any string as a language tag, warning only when it is not well-formed, and refuses a
    /// base direction other than `ltr` and `rtl` (JSON-LD 1.1 API section 5.1.2, steps 13.4.8 and 13.4.9), so a value
    /// object is read only with those. Compaction writes a value object with an `@type` whole, as a typed literal. It
    /// drops an `@index` under a term whose container includes `@index`, such as `entityMap` (sections 6.1.2 step 12.5
    /// and 6.3.2 step 10.1), so an `@index` it writes sits under a term with no such container and carries data a
    /// string has no place for. Such an object, one with any other member, and one that repeats a member are not read.
    pub(crate) fn read(object: &'a Object) -> Option<StringObject<'a>> {
        let member = |name| object.get_unique(name).ok();
        let text = member(VALUE)??.as_str()?;
        let language = match member(LANGUAGE)? {
            Some(language) => Some(language.as_str()?),
            None => None,
        };
        let direction = match member(DIRECTION)? {
            Some(direction) => Some(direction.as_str()?.parse::<BaseDirection>().ok()?),
            None => None,
        };
        let tagged = usize::from(language.is_some()) + usize::from(direction.is_some());
        (object.len() == 1 + tagged).then_some(StringObject { text, language, direction })
    }

    /// The string, when the value object holds neither a language nor a base direction: then it is that plain string,
    /// which Value Compaction writes as a value object only to keep the default language and direction of its term off
    /// it (JSON-LD 1.1 API section 6.3.2, step 10).
    pub(crate) const fn plain(self) -> Option<&'a str> {
        match (self.language, self.direction) {
            (None, None) => Some(self.text),
            (Some(_), _) | (None, Some(_)) => None,
        }
    }
}

/// The string `json` holds plainly: a JSON string, or a value object holding a string with neither a language nor a
/// base direction (see [`StringObject::plain`]); `None` for anything else.
pub(crate) fn plain_text(json: &Json) -> Option<&str> {
    match json {
        Json::String(text) => Some(text.as_str()),
        Json::Object(object) => StringObject::read(object).and_then(StringObject::plain),
        Json::Null | Json::Boolean(_) | Json::Number(_) | Json::Array(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::model::{
        BaseDirection,
        value::string_object::{StringObject, plain_text},
    };
    use jstrict::{Object, Value as Json};
    use pretty_assertions::assert_eq;

    fn object(text: &str) -> Object {
        let Json::Object(object) = text.parse::<Json>().unwrap() else {
            panic!("expected an object: {text}")
        };
        object
    }

    #[test]
    fn a_value_object_holding_a_string_reads_with_its_language_and_direction() {
        let read = object(r#"{"@direction":"rtl","@value":"x","@language":"ar"}"#);
        assert_eq!(
            StringObject::read(&read),
            Some(StringObject {
                text: "x",
                language: Some("ar"),
                direction: Some(BaseDirection::Rtl)
            })
        );
        let plain = object(r#"{"@value":"x"}"#);
        assert_eq!(StringObject::read(&plain).and_then(StringObject::plain), Some("x"));
    }

    /// JSON-LD 1.1 API section 5.1.2 step 13.4.8 keeps a language that is no well-formed tag, with a warning.
    #[test]
    fn any_string_is_read_as_the_language() {
        let read = object(r#"{"@value":"x","@language":"not a tag"}"#);
        assert_eq!(StringObject::read(&read).map(|string| string.language), Some(Some("not a tag")));
    }

    #[test]
    fn an_object_that_is_no_value_object_holding_a_string_is_not_read() {
        for text in [
            r#"{"@value":5}"#,
            r#"{"@value":"x","@language":5}"#,
            r#"{"@value":"x","@direction":"up"}"#,
            r#"{"@value":"x","@direction":"RTL"}"#,
            r#"{"@value":"x","@type":"DateTime"}"#,
            r#"{"@value":"x","@index":"i"}"#,
            r#"{"@value":"x","other":1}"#,
            r#"{"@value":"x","@value":"y"}"#,
            r#"{"@value":"x","@language":"fr","@language":"de"}"#,
            r#"{"@language":"fr"}"#,
            "{}",
        ] {
            assert_eq!(StringObject::read(&object(text)), None, "{text}");
        }
    }

    #[test]
    fn the_plain_text_of_json_is_a_string_or_a_value_object_with_no_tag() {
        for (text, plain) in [
            (r#""x""#, Some("x")),
            (r#"{"@value":"x"}"#, Some("x")),
            (r#"{"@value":"x","@language":"fr"}"#, None),
            (r#"{"@value":"x","@direction":"ltr"}"#, None),
            (r#"["x"]"#, None),
            ("5", None),
        ] {
            assert_eq!(plain_text(&text.parse::<Json>().unwrap()), plain, "{text}");
        }
    }
}
