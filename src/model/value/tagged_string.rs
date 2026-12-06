//! Strings that carry a language, a base direction or both: the language-tagged strings NGSI-LD clause 3.1 makes
//! Values, written as JSON-LD value objects.

use crate::model::{
    keyword::{DIRECTION, LANGUAGE, VALUE},
    language::parse_language_tag,
    value::string_object::StringObject,
};
use jstrict::{Object, Value as Json};
use langtag::LangTagBuf;

/// A string with a language, a base direction, or both.
///
/// NGSI-LD clause 3.1 makes a language-tagged string an NGSI-LD Value, and JSON-LD writes it as a value object,
/// `{"@value": "Ninja", "@language": "en"}`. JSON-LD 1.1 annotates a string, or a language-tagged string, with its
/// base direction the same way (W3C JSON-LD 1.1 section 4.2.4.1), so the object may carry an `@direction` beside the
/// `@language`, or alone. A broker writes a string Property value in this form when its language or direction differs
/// from the defaults of the `@context` it compacts against (clause 5.5.7, JSON-LD 1.1 API section 6.3.2, steps 4, 5
/// and 10). A value object with neither is the plain string, a [`Value::Text`](crate::model::Value::Text).
///
/// The language keeps the spelling it was given and is written back with it. Language tags are case-insensitive (IETF
/// RFC 5646 section 2.1.1), and JSON-LD Value Compaction compares them so, which equality and hash follow.
///
/// ```
/// use ngsi_ld::model::{BaseDirection, TaggedString, Value};
///
/// let label = TaggedString::new("Ninja", "en".parse()?);
/// assert_eq!(
///     Value::from(label).to_string(),
///     r#"{"@value":"Ninja","@language":"en"}"#
/// );
/// let title = TaggedString::new("HTML and CSS", "en".parse()?).with_direction(BaseDirection::Ltr);
/// assert_eq!(
///     Value::from(title).to_string(),
///     r#"{"@value":"HTML and CSS","@language":"en","@direction":"ltr"}"#
/// );
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TaggedString {
    /// The string (`@value`).
    text: String,
    /// The language (`@language`); `None` for a string with a base direction alone.
    language: Option<LangTagBuf>,
    /// The base direction (`@direction`); `None` for a string with a language alone.
    direction: Option<BaseDirection>,
}

impl TaggedString {
    /// The string `text` in `language`, with no base direction.
    #[must_use]
    pub fn new(text: impl Into<String>, language: LangTagBuf) -> TaggedString {
        TaggedString {
            text: text.into(),
            language: Some(language),
            direction: None,
        }
    }

    /// The string `text` with the base direction `direction` and no language (W3C JSON-LD 1.1 section 4.2.4.1).
    ///
    /// ```
    /// use ngsi_ld::model::{BaseDirection, TaggedString, Value};
    ///
    /// let code = TaggedString::directed("AB-12", BaseDirection::Ltr);
    /// assert_eq!(code.language(), None);
    /// assert_eq!(
    ///     Value::from(code).to_string(),
    ///     r#"{"@value":"AB-12","@direction":"ltr"}"#
    /// );
    /// ```
    #[must_use]
    pub fn directed(text: impl Into<String>, direction: BaseDirection) -> TaggedString {
        TaggedString {
            text: text.into(),
            language: None,
            direction: Some(direction),
        }
    }

    /// The same string with `direction` as its base direction, replacing any it had.
    #[must_use]
    pub const fn with_direction(mut self, direction: BaseDirection) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Returns the string (`@value`).
    #[must_use]
    pub const fn text(&self) -> &str {
        self.text.as_str()
    }

    /// Returns the language (`@language`), as written; `None` for a string with a base direction alone.
    #[must_use]
    pub const fn language(&self) -> Option<&LangTagBuf> {
        self.language.as_ref()
    }

    /// Returns the base direction (`@direction`); `None` for a string with a language alone.
    #[must_use]
    pub const fn direction(&self) -> Option<BaseDirection> {
        self.direction
    }

    /// The tagged string a value object holding a string is; `None` when it carries neither a language nor a base
    /// direction, or a language that is no well-formed tag.
    ///
    /// JSON-LD expansion keeps a language that is no well-formed BCP 47 tag, with a warning (JSON-LD 1.1 API section
    /// 5.1.2, step 13.4.8). It is no language a tag can hold, so its object is read as written, as an ill-typed literal
    /// is (see [`Value::Typed`](crate::model::Value::Typed)).
    pub(crate) fn from_object(string: StringObject<'_>) -> Option<TaggedString> {
        let language = string.language.map(parse_language_tag).transpose().ok()?;
        (language.is_some() || string.direction.is_some()).then(|| TaggedString {
            text: string.text.to_owned(),
            language,
            direction: string.direction,
        })
    }

    /// Writes the tagged string as a JSON-LD value object: `@value`, then `@language` and `@direction` when it has
    /// them.
    pub(crate) fn to_json(&self) -> Json {
        let mut object = Object::new();
        object.push(VALUE.into(), Json::from(self.text.as_str()));
        if let Some(language) = &self.language {
            object.push(LANGUAGE.into(), Json::from(language.as_str()));
        }
        if let Some(direction) = self.direction {
            object.push(DIRECTION.into(), Json::from(<&str>::from(direction)));
        }
        Json::Object(object)
    }
}

/// The base direction of a string (W3C JSON-LD 1.1 section 4.2.4.1).
///
/// The enum is exhaustive: JSON-LD 1.1 allows `ltr` and `rtl` and refuses any other base direction (JSON-LD 1.1 API
/// section 5.1.2, step 13.4.9).
///
/// ```
/// use ngsi_ld::model::BaseDirection;
///
/// assert_eq!("rtl".parse::<BaseDirection>()?, BaseDirection::Rtl);
/// assert_eq!(BaseDirection::Ltr.to_string(), "ltr");
/// assert!("up".parse::<BaseDirection>().is_err());
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, strum::Display, strum::EnumString, strum::IntoStaticStr)]
pub enum BaseDirection {
    /// `ltr`: left to right.
    #[strum(serialize = "ltr")]
    Ltr,
    /// `rtl`: right to left.
    #[strum(serialize = "rtl")]
    Rtl,
}

#[cfg(test)]
mod tests;
