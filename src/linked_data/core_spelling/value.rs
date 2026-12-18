//! Values: how expansion reads a scalar under the term of its member, a value object and a node reference, and how
//! compaction writes the value under the Core term (W3C JSON-LD 1.1 API sections 5.3.2 and 6.3.2).

use crate::linked_data::core_spelling::{
    CoreSpelling,
    mapping::{Coercion, Mapping, base_direction},
    names::{self, Expansion},
    scope::Position,
};
use jsonld::syntax::Keyword;
use jstrict::{Object, Value as Json, object::Entry};

/// A value, as expansion reads it.
pub(super) enum Literal {
    /// A node reference.
    Reference(Reference),
    /// A value object.
    Value(ValueObject),
    /// A JSON literal, and the `@index` written with it.
    Json(Json, Option<String>),
}

/// How a node reference names its node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Naming {
    /// By an IRI reference: an `@id` value, or a string under a term that maps to `@id`.
    Identifier,
    /// By a term, a compact IRI or an IRI: a string under a term that maps to `@vocab`.
    Vocabulary,
}

/// A node reference.
pub(super) struct Reference {
    /// The string as written.
    written: String,
    /// The IRI it expands to, when it expands to one.
    iri: Option<String>,
    /// How it names its node.
    naming: Naming,
    /// The `@index` written with it.
    index: Option<String>,
}

/// A value object.
pub(super) struct ValueObject {
    /// The `@value`.
    value: Json,
    /// The datatype: its spelling in the Core spelling, and the IRI it expands to, when it expands to one.
    datatype: Option<(String, Option<String>)>,
    /// The `@language`.
    language: Option<String>,
    /// The `@direction`.
    direction: Option<String>,
    /// The `@index`.
    index: Option<String>,
}

/// The members of an object, each with what its key expands to.
type Members = Vec<(Expansion, Entry)>;

impl Literal {
    /// A string of a language map, with its language, or with none under `@none`.
    pub(super) fn tagged(text: String, language: Option<String>) -> Literal {
        Literal::Value(ValueObject {
            value: Json::String(text.into()),
            datatype: None,
            language,
            direction: None,
            index: None,
        })
    }
}

impl CoreSpelling {
    /// `scalar`, the value of a member whose term says `from`, as expansion reads it at `at`: a node reference for a
    /// string under `@id` or `@vocab`, a typed value under a datatype, and otherwise a value, a string taking the
    /// language and direction of the term or of the context (section 5.3.2).
    pub(super) fn scalar(&self, scalar: Json, from: &Mapping, at: Position) -> Literal {
        let context = self.read.context(at.read);
        let naming = match &from.coercion {
            Coercion::Id => Naming::Identifier,
            Coercion::Vocab => Naming::Vocabulary,
            Coercion::Json => return Literal::Json(scalar, None),
            Coercion::Datatype(iri) => {
                let spelling = self.core.term(at.core, iri).map_or_else(|| iri.clone(), str::to_owned);
                return Literal::Value(ValueObject {
                    value: scalar,
                    datatype: Some((spelling, Some(iri.clone()))),
                    language: None,
                    direction: None,
                    index: None,
                });
            }
            Coercion::Plain | Coercion::Kept => {
                let tagged = scalar.is_string();
                let language = from.language.clone().or_else(|| context.default_language().map(|tag| tag.as_str().to_owned()));
                let direction = from
                    .direction
                    .or_else(|| context.default_base_direction().map(base_direction))
                    .map(|direction| <&str>::from(direction).to_owned());
                return Literal::Value(ValueObject {
                    value: scalar,
                    datatype: None,
                    language: language.filter(|_| tagged),
                    direction: direction.filter(|_| tagged),
                    index: None,
                });
            }
        };
        let Json::String(written) = scalar else {
            return Literal::Value(ValueObject {
                value: scalar,
                datatype: None,
                language: None,
                direction: None,
                index: None,
            });
        };
        let iri = match naming {
            Naming::Identifier => names::identifier(context, &written),
            Naming::Vocabulary => match names::type_value(context, &written) {
                Expansion::Iri(iri) => Some(iri),
                Expansion::Keyword(_) | Expansion::Other => None,
            },
        };
        Literal::Reference(Reference {
            written: written.into_string(),
            iri,
            naming,
            index: None,
        })
    }

    /// The value object `object`, its keys read at `at`, as expansion reads it; `Err` with the object in the Core
    /// spelling, its values as written, when it is no value object expansion reads.
    pub(super) fn value_object(&self, object: Object, at: Position) -> Result<Literal, Object> {
        let members = self.members(object, at);
        if !is_value_object(&members) {
            return Err(self.respelled_keys(members, at));
        }
        let mut value = Json::Null;
        let mut datatype = None;
        let mut language = None;
        let mut direction = None;
        let mut index = None;
        for (expansion, Entry { value: member, .. }) in members {
            let text = member.as_str().map(str::to_owned);
            match expansion {
                Expansion::Keyword(Keyword::Value) => value = member,
                Expansion::Keyword(Keyword::Type) => datatype = text,
                Expansion::Keyword(Keyword::Language) => language = text,
                Expansion::Keyword(Keyword::Direction) => direction = text,
                Expansion::Keyword(Keyword::Index) => index = text,
                Expansion::Keyword(_) | Expansion::Iri(_) | Expansion::Other => {}
            }
        }
        let datatype = datatype.map(|written| self.type_name(&written, at));
        Ok(match datatype {
            Some((_, Expansion::Keyword(Keyword::Json))) => Literal::Json(value, index),
            Some((spelling, expansion)) => {
                let iri = match expansion {
                    Expansion::Iri(iri) => Some(iri),
                    Expansion::Keyword(_) | Expansion::Other => None,
                };
                Literal::Value(ValueObject {
                    value,
                    datatype: Some((spelling, iri)),
                    language: None,
                    direction: None,
                    index,
                })
            }
            None => Literal::Value(ValueObject {
                value,
                datatype: None,
                language,
                direction,
                index,
            }),
        })
    }

    /// The node reference `object`, an `@id` and maybe an `@index`, read at `at`; `Err` with the object in the Core
    /// spelling when either is no string.
    pub(super) fn reference(&self, object: Object, at: Position) -> Result<Literal, Object> {
        let members = self.members(object, at);
        let text = |keyword| {
            members
                .iter()
                .find(|(expansion, _)| *expansion == Expansion::Keyword(keyword))
                .map(|(_, entry)| entry.value.as_str())
        };
        let (Some(Some(written)), None | Some(Some(_))) = (text(Keyword::Id), text(Keyword::Index)) else {
            return Err(self.respelled_keys(members, at));
        };
        Ok(Literal::Reference(Reference {
            iri: names::identifier(self.read.context(at.read), written),
            written: written.to_owned(),
            naming: Naming::Identifier,
            index: text(Keyword::Index).flatten().map(str::to_owned),
        }))
    }

    /// The members of `object`, each with what its key expands to at `at`.
    fn members(&self, object: Object, at: Position) -> Members {
        let context = self.read.context(at.read);
        object.into_iter().map(|entry| (names::key(context, entry.key.as_str()), entry)).collect()
    }

    /// The members of an object that is no value object or node reference expansion reads, each key in the Core
    /// spelling and each value as written.
    fn respelled_keys(&self, members: Members, at: Position) -> Object {
        members
            .into_iter()
            .map(|(expansion, Entry { key, value })| match expansion {
                Expansion::Keyword(keyword) => (self.core.keyword(at.core, keyword).into(), value),
                Expansion::Iri(iri) => (self.core.term(at.core, &iri).map_or(key, Into::into), value),
                Expansion::Other => (key, value),
            })
            .collect()
    }

    /// How `written`, an `@type` value read at `at`, is spelled in the Core spelling, and what it expands to: the
    /// Core term of its IRI, the keyword it stands for, or as written.
    pub(super) fn type_name(&self, written: &str, at: Position) -> (String, Expansion) {
        let expansion = names::type_value(self.read.context(at.read), written);
        let spelling = match &expansion {
            Expansion::Keyword(keyword) => self.core.keyword(at.core, *keyword).to_owned(),
            Expansion::Iri(iri) => self.core.term(at.core, iri).unwrap_or(written).to_owned(),
            Expansion::Other => written.to_owned(),
        };
        (spelling, expansion)
    }

    /// How compaction writes `literal` under a Core term that says `to`, at `at` (section 6.3.2).
    pub(super) fn compact(&self, literal: Literal, to: &Mapping, at: Position) -> Json {
        match literal {
            Literal::Json(json, None) if to.coercion == Coercion::Json => json,
            Literal::Json(json, index) => self.write(
                at,
                [
                    (Keyword::Type, Some(Json::from(self.core.keyword(at.core, Keyword::Json)))),
                    (Keyword::Value, Some(json)),
                    (Keyword::Index, index.map(Json::from)),
                ],
            ),
            Literal::Reference(reference) => self.compact_reference(reference, to, at),
            Literal::Value(value) => self.compact_value(value, to, at),
        }
    }

    /// How compaction writes a node reference: bare under a term that maps to `@id` or `@vocab`, as an object of its
    /// `@id` otherwise (step 4).
    fn compact_reference(&self, reference: Reference, to: &Mapping, at: Position) -> Json {
        let Reference { written, iri, naming, index } = reference;
        match (&to.coercion, index) {
            (Coercion::Vocab, None) => {
                let core = iri.as_deref().and_then(|iri| self.core.term(at.core, iri)).map(str::to_owned);
                Json::from(match (core, naming) {
                    (Some(term), _) => term,
                    (None, Naming::Vocabulary) => written,
                    (None, Naming::Identifier) => iri.unwrap_or(written),
                })
            }
            (Coercion::Id, None) => Json::from(iri.unwrap_or(written)),
            (_, index) => self.write(
                at,
                [(Keyword::Id, Some(Json::from(iri.unwrap_or(written)))), (Keyword::Index, index.map(Json::from))],
            ),
        }
    }

    /// How compaction writes a value object: its `@value` alone when the Core term's mappings say what the object
    /// does, the object otherwise (steps 5 to 8).
    fn compact_value(&self, value: ValueObject, to: &Mapping, at: Position) -> Json {
        let ValueObject {
            value,
            datatype,
            language,
            direction,
            index,
        } = value;
        let bare = index.is_none()
            && match (&datatype, &to.coercion) {
                (Some((_, iri)), Coercion::Datatype(mapped)) => iri.as_deref() == Some(mapped.as_str()),
                (Some(_), _) | (None, Coercion::Kept) => false,
                (None, _) => !value.is_string() || self.in_force(to, at, language.as_deref(), direction.as_deref()),
            };
        if bare {
            return value;
        }
        self.write(
            at,
            [
                (Keyword::Type, datatype.map(|(spelling, _)| Json::from(spelling))),
                (Keyword::Value, Some(value)),
                (Keyword::Language, language.map(Json::from)),
                (Keyword::Direction, direction.map(Json::from)),
                (Keyword::Index, index.map(Json::from)),
            ],
        )
    }

    /// Whether `language` and `direction` are those a string takes under a Core term that says `to`: its mappings, or
    /// the defaults of the Core `@context` (step 8).
    fn in_force(&self, to: &Mapping, at: Position, language: Option<&str>, direction: Option<&str>) -> bool {
        let context = self.core.context(at.core);
        let expected_language = to.language.clone().or_else(|| context.default_language().map(|tag| tag.as_str().to_owned()));
        let expected_direction = to.direction.or_else(|| context.default_base_direction().map(base_direction)).map(<&str>::from);
        let same_language = match (language, expected_language.as_deref()) {
            (Some(language), Some(expected)) => language.eq_ignore_ascii_case(expected),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        same_language && direction == expected_direction
    }

    /// An object of the given keyword members, each present one under the term the Core `@context` writes it as.
    fn write<const N: usize>(&self, at: Position, members: [(Keyword, Option<Json>); N]) -> Json {
        Json::Object(
            members
                .into_iter()
                .filter_map(|(keyword, value)| value.map(|value| (self.core.keyword(at.core, keyword).into(), value)))
                .collect(),
        )
    }
}

/// Whether `members` make a value object expansion reads: each is `@value`, `@type`, `@language`, `@direction` or
/// `@index`, at most once, `@value` among them; all but `@value` hold strings; and neither a datatype nor an `@value`
/// that is no string comes with a language or a direction (section 5.1.2, step 15).
fn is_value_object(members: &Members) -> bool {
    let mut seen = Vec::with_capacity(members.len());
    let mut text_value = false;
    for (expansion, entry) in members {
        let Expansion::Keyword(keyword @ (Keyword::Value | Keyword::Type | Keyword::Language | Keyword::Direction | Keyword::Index)) = expansion else {
            return false;
        };
        if seen.contains(keyword) || (*keyword != Keyword::Value && !entry.value.is_string()) {
            return false;
        }
        if *keyword == Keyword::Value {
            text_value = entry.value.is_string();
        }
        seen.push(*keyword);
    }
    let tagged = seen.contains(&Keyword::Language) || seen.contains(&Keyword::Direction);
    seen.contains(&Keyword::Value) && !(tagged && (seen.contains(&Keyword::Type) || !text_value))
}
