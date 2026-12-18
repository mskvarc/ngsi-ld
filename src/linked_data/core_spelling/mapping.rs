//! What the term of a member says of its values: how a scalar becomes a value (its type, language and direction
//! mappings) and how the values are grouped (its container mapping) (W3C JSON-LD 1.1 section 4.1 and 4.3).

use crate::model::BaseDirection;
use iri_rs::IriBuf;
use jsonld::{BlankIdBuf, Container, ContainerKind, Direction, Nullable, Type, context::TermDefinitionRef};

/// How a term reads a scalar.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) enum Coercion {
    /// No type mapping: a scalar is a value, a string taking the language and direction in force.
    #[default]
    Plain,
    /// `@id`: a string is an IRI reference to a node.
    Id,
    /// `@vocab`: a string is a term, a compact IRI or an IRI naming a node.
    Vocab,
    /// `@json`: the whole value is a JSON literal.
    Json,
    /// `@none`: values are read as `Plain` ones, and compaction writes them in full.
    Kept,
    /// A datatype, by its IRI: a scalar is a typed value of it.
    Datatype(String),
}

/// How a term groups its values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Shape {
    /// One value or an array of values, `@set` included.
    #[default]
    Plain,
    /// `@list`: the values form a list.
    List,
    /// `@language`: a map from language tags to strings.
    Language,
    /// `@index`: a map from index strings to values.
    Index,
    /// `@id`: a map from node identifiers to node objects.
    Id,
    /// `@type`: a map from types to node objects.
    Type,
    /// `@graph`: the values are graphs.
    Graph,
}

/// What a term says of the language, or the base direction, of its strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Tagging<T> {
    /// Nothing: the default of the context applies.
    #[default]
    Default,
    /// None, whatever the default of the context.
    None,
    /// This one.
    Mapped(T),
}

impl<T> Tagging<T> {
    /// The language or direction a string under the term takes, `default` being the one of the context.
    pub(super) fn or_else(self, default: impl FnOnce() -> Option<T>) -> Option<T> {
        match self {
            Tagging::Default => default(),
            Tagging::None => None,
            Tagging::Mapped(tag) => Some(tag),
        }
    }
}

/// What the term of a member says of its values; a key that is no term, such as a compact IRI or an IRI, says
/// nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Mapping {
    /// How a scalar is read.
    pub(super) coercion: Coercion,
    /// How the values are grouped.
    pub(super) shape: Shape,
    /// The language mapping.
    pub(super) language: Tagging<String>,
    /// The direction mapping.
    pub(super) direction: Tagging<BaseDirection>,
    /// The property the keys of an index map are values of, instead of `@index`.
    pub(super) index: Option<String>,
}

impl Mapping {
    /// What the term `key` of `context` says, or nothing when `key` is no term of it.
    pub(super) fn of(context: &jsonld::Context<IriBuf, BlankIdBuf>, key: &str) -> Mapping {
        context.get(key).map_or_else(Mapping::default, Mapping::of_definition)
    }

    /// What `definition` says.
    fn of_definition(definition: TermDefinitionRef<'_, IriBuf, BlankIdBuf>) -> Mapping {
        Mapping {
            coercion: definition.typ().map_or(Coercion::Plain, coercion),
            shape: shape(definition.container()),
            language: match definition.language() {
                Some(Nullable::Some(tag)) => Tagging::Mapped(tag.as_str().to_owned()),
                Some(Nullable::Null) => Tagging::None,
                None => Tagging::Default,
            },
            direction: match definition.direction() {
                Some(Nullable::Some(direction)) => Tagging::Mapped(base_direction(direction)),
                Some(Nullable::Null) => Tagging::None,
                None => Tagging::Default,
            },
            index: definition.index().map(ToString::to_string),
        }
    }
}

/// How a type mapping reads a scalar.
fn coercion(typ: &Type<IriBuf>) -> Coercion {
    match typ {
        Type::Id => Coercion::Id,
        Type::Vocab => Coercion::Vocab,
        Type::Json => Coercion::Json,
        Type::None => Coercion::Kept,
        Type::Iri(iri) => Coercion::Datatype(iri.as_str().to_owned()),
    }
}

/// How a container mapping groups values; `@set` alongside another container changes nothing but whether one value is
/// written in an array.
fn shape(container: Container) -> Shape {
    [
        (ContainerKind::List, Shape::List),
        (ContainerKind::Language, Shape::Language),
        (ContainerKind::Graph, Shape::Graph),
        (ContainerKind::Index, Shape::Index),
        (ContainerKind::Id, Shape::Id),
        (ContainerKind::Type, Shape::Type),
    ]
    .into_iter()
    .find_map(|(kind, shape)| container.contains(kind).then_some(shape))
    .unwrap_or(Shape::Plain)
}

/// The base direction of the JSON-LD processor's.
pub(super) const fn base_direction(direction: Direction) -> BaseDirection {
    match direction {
        Direction::Ltr => BaseDirection::Ltr,
        Direction::Rtl => BaseDirection::Rtl,
    }
}
