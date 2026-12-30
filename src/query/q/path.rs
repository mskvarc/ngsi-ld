//! Attribute paths of the NGSI-LD Query Language (the `Attribute` production of NGSI-LD clause 4.9).

#[cfg(feature = "linked-data")]
use crate::model::{
    DocumentError,
    name::mapping::{MapNames, NameMapping, each_in_text},
};
use crate::{model::Term, query::grammar::write_separated};
use std::fmt;

/// Why a string is not a valid member of a member path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
#[non_exhaustive]
pub enum MemberError {
    /// The string is empty.
    #[error("a member name cannot be empty")]
    Empty,
    /// A character is neither a letter, a number, `_` nor `-`, or a `*` is not the whole member.
    #[error("`{found}` at byte {position} is not allowed in a member name")]
    InvalidCharacter {
        /// The offending character.
        found: char,
        /// Its byte offset in the member.
        position: usize,
    },
}

impl MemberError {
    /// The byte offset in the member where the problem starts, which is 0 when the member is empty.
    pub(crate) const fn position(&self) -> usize {
        match self {
            Self::Empty => 0,
            Self::InvalidCharacter { position, .. } => *position,
        }
    }
}

/// Whether `c` can appear in a member name other than `*`.
pub(crate) fn is_member_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

/// Validates a member name: `*`, or a non-empty run of letters, numbers, `_` and `-`.
fn validate_member(value: &str) -> Result<(), MemberError> {
    if value.is_empty() {
        return Err(MemberError::Empty);
    }
    if value == "*" {
        return Ok(());
    }
    value
        .char_indices()
        .find(|&(_, found)| !is_member_char(found))
        .map_or(Ok(()), |(position, found)| Err(MemberError::InvalidCharacter { found, position }))
}

/// One member of the trailing member path of an attribute path, which addresses a member of a compound value
/// (NGSI-LD clause 4.9, example 9).
///
/// Clause 4.9 evaluates the member path as an ECMA 262 `MemberExpression`. Its ABNF allows only `AttrName`s
/// there, but its prose writes `color[*]` (any language of a `LanguageProperty`) and Annex C.5.13 writes
/// `marque[en-GB]` (one language), so a member is `*` or any non-empty run of letters, numbers, `_` and `-`.
#[nutype::nutype(
    validate(with = validate_member, error = MemberError),
    derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Display, AsRef, FromStr, TryFrom)
)]
pub(super) struct MemberName(String);

/// An attribute path.
///
/// It is the `Attribute` production of NGSI-LD clause 4.9: an attribute of the matching entity, or an attribute of
/// the entity a relationship of the matching entity targets. A [`Problem`](crate::query::Problem) carries it to
/// name the path at fault.
///
/// ```
/// use ngsi_ld::query::q;
///
/// let query = q::attr("sensor").linked("humidity").eq(40).build()?;
/// assert_eq!(query.to_string(), "sensor{humidity}==40");
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, derive_more::Display)]
#[display("{_0}")]
pub struct AttributePath(pub(super) PathKind);

/// Where an attribute path leads.
#[derive(Debug, Clone, PartialEq, Eq, Hash, derive_more::Display)]
pub(super) enum PathKind {
    /// An attribute of the matching entity (the `ValuePath` production).
    #[display("{_0}")]
    Value(ValuePath),
    /// An attribute of the entity a relationship of the matching entity targets (the `LinkedEntityRelation`
    /// production, clause 4.5.23).
    #[display("{_0}")]
    Linked(LinkedPath),
}

/// A dotted path of attribute names, optionally followed by a member path.
///
/// The member path leads into the compound value of the last attribute: `sensor.rawdata[airquality.particulate]` (the
/// `ValuePath` production of NGSI-LD clause 4.9). A [`Problem`](crate::query::Problem) carries it to name the path at
/// fault.
///
/// ```
/// use ngsi_ld::query::q;
///
/// let query = q::attr("sensor")
///     .sub_attr("rawdata")
///     .member("airquality")
///     .member("particulate")
///     .gt(40)
///     .build()?;
/// assert_eq!(
///     query.to_string(),
///     "sensor.rawdata[airquality.particulate]>40"
/// );
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ValuePath {
    /// The dotted attribute names; never empty.
    attributes: Vec<Term>,
    /// The member path; empty when there is none.
    members: Vec<MemberName>,
}

impl ValuePath {
    /// A path to the attribute `attribute`.
    pub(crate) fn new(attribute: Term) -> ValuePath {
        Self {
            attributes: vec![attribute],
            members: Vec::new(),
        }
    }

    /// Appends a sub-attribute (a Property or Relationship of the attribute addressed so far).
    pub(super) fn with_sub_attribute(mut self, attribute: Term) -> Self {
        self.attributes.push(attribute);
        self
    }

    /// Appends a member to the member path into the compound value of the attribute.
    pub(super) fn with_member(mut self, member: MemberName) -> Self {
        self.members.push(member);
        self
    }

    /// Returns the member path; empty when there is none.
    pub(super) fn members(&self) -> &[MemberName] {
        &self.members
    }

    /// Returns the attribute name when the path is a single name without a member path, and the path otherwise.
    pub(crate) fn into_single_name(self) -> Result<Term, Self> {
        let Self { attributes, members } = self;
        if !members.is_empty() {
            return Err(Self { attributes, members });
        }
        <[Term; 1]>::try_from(attributes)
            .map(|[name]| name)
            .map_err(|attributes| Self { attributes, members })
    }
}

// The printer joins the names and writes the brackets only when there is a member path, which a derive cannot
// express.
impl fmt::Display for ValuePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_separated(f, &self.attributes, '.')?;
        if self.members.is_empty() {
            return Ok(());
        }
        f.write_str("[")?;
        write_separated(f, &self.members, '.')?;
        f.write_str("]")
    }
}

/// A relationship an attribute path follows into the entity it targets.
///
/// It carries an optional hint of the types of that entity. It is one `AttrName{` step of the `LinkedEntityRelation`
/// and `LinkedEntityPath` productions of NGSI-LD clause 4.9.
///
/// The hint lets a broker narrow its lookup of the targeted entity (clause 4.9, example 14).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Link {
    /// The relationship followed.
    relationship: Term,
    /// The hinted types of the targeted entity; empty when there is no hint.
    entity_types: Vec<Term>,
}

impl Link {
    /// Follows `relationship`, without a hint of the types of the entity it targets.
    pub(super) const fn new(relationship: Term) -> Link {
        Self {
            relationship,
            entity_types: Vec::new(),
        }
    }

    /// Adds entity types to the hint of the types of the targeted entity.
    pub(super) fn with_entity_types(mut self, entity_types: impl IntoIterator<Item = Term>) -> Self {
        self.entity_types.extend(entity_types);
        self
    }
}

/// A path through one or more relationships into the entity the last one targets.
///
/// It is the `LinkedEntityRelation` production of NGSI-LD clause 4.9: `sensor{Device:humidity}`, or
/// `building{owner{name}}` through two.
///
/// The links are held as a list, outermost first, rather than as a path nested inside a path: clause 4.9 does not
/// bound how many relationships a path follows, and a list is copied, compared, printed and dropped without
/// recursing once per link.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct LinkedPath {
    /// The relationships followed, outermost first; never empty.
    pub(super) links: Vec<Link>,
    /// The path inside the entity the last relationship targets.
    pub(super) target: ValuePath,
}

impl AttributePath {
    /// The path through `links`, outermost first, to `target`; a value path when there is no link.
    pub(super) fn through(links: Vec<Link>, target: ValuePath) -> AttributePath {
        if links.is_empty() {
            Self(PathKind::Value(target))
        } else {
            Self(PathKind::Linked(LinkedPath { links, target }))
        }
    }
}

// The printer opens a brace per link, writes each type hint only when there is one, and closes the braces after the
// target, which a derive cannot express.
impl fmt::Display for LinkedPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.links.iter().try_for_each(|link| {
            write!(f, "{}{{", link.relationship)?;
            if link.entity_types.is_empty() {
                return Ok(());
            }
            write_separated(f, &link.entity_types, ',')?;
            f.write_str(":")
        })?;
        self.target.fmt(f)?;
        self.links.iter().try_for_each(|_| f.write_str("}"))
    }
}

#[cfg(feature = "linked-data")]
impl MapNames for AttributePath {
    fn map_names<M: NameMapping>(self, mapping: &M) -> Result<Self, DocumentError<M::Error>> {
        match self.0 {
            PathKind::Value(path) => path.map_names(mapping).map(|path| Self(PathKind::Value(path))),
            PathKind::Linked(path) => path.map_names(mapping).map(|path| Self(PathKind::Linked(path))),
        }
    }
}

/// The member path addresses keys inside a compound value, which JSON-LD does not expand, so it is kept.
#[cfg(feature = "linked-data")]
impl MapNames for ValuePath {
    fn map_names<M: NameMapping>(self, mapping: &M) -> Result<Self, DocumentError<M::Error>> {
        Ok(Self {
            attributes: each_in_text(self.attributes, mapping)?,
            ..self
        })
    }
}

/// The hinted entity types are bare terms of the language, read like the attribute names (clause 4.9).
#[cfg(feature = "linked-data")]
impl MapNames for Link {
    fn map_names<M: NameMapping>(self, mapping: &M) -> Result<Self, DocumentError<M::Error>> {
        Ok(Self {
            relationship: self.relationship.map_names(mapping)?,
            entity_types: each_in_text(self.entity_types, mapping)?,
        })
    }
}

#[cfg(feature = "linked-data")]
impl MapNames for LinkedPath {
    fn map_names<M: NameMapping>(self, mapping: &M) -> Result<Self, DocumentError<M::Error>> {
        Ok(Self {
            links: each_in_text(self.links, mapping)?,
            target: self.target.map_names(mapping)?,
        })
    }
}
