//! The change a fragment makes to one member of a document (NGSI-LD clause 5.4).

#[cfg(feature = "linked-data")]
use crate::model::{
    DocumentError,
    name::mapping::{MapNames, NameMapping},
};
use crate::model::{
    MemberProblem,
    null::{NGSI_LD_NULL, is_core_null, is_plain_null},
};
use jstrict::Value as Json;

/// What a fragment does to one member of the document it changes.
///
/// It replaces the member's value, or deletes the member with the NGSI-LD Null (NGSI-LD clause 5.4).
///
/// Clause 5.4 knows no third change, so the enum is exhaustive.
///
/// ```
/// use ngsi_ld::model::MemberChange;
///
/// let throttling = MemberChange::Set(5);
/// assert_eq!(throttling.as_ref(), MemberChange::Set(&5));
/// assert!(MemberChange::<u32>::Delete.is_delete());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, derive_more::IsVariant)]
pub enum MemberChange<T> {
    /// The member takes this value.
    Set(T),
    /// The member is removed: the fragment writes the NGSI-LD Null for it.
    Delete,
}

impl<T> MemberChange<T> {
    /// Borrows the value of a set member.
    #[must_use]
    pub const fn as_ref(&self) -> MemberChange<&T> {
        match self {
            Self::Set(value) => MemberChange::Set(value),
            Self::Delete => MemberChange::Delete,
        }
    }

    /// Converts the value of a set member with `convert`.
    #[must_use]
    pub fn map<U>(self, convert: impl FnOnce(T) -> U) -> MemberChange<U> {
        match self {
            Self::Set(value) => MemberChange::Set(convert(value)),
            Self::Delete => MemberChange::Delete,
        }
    }

    /// Writes the change: the JSON `value` writes for a set member, which may write nothing, or the NGSI-LD Null in
    /// `shape` for a deleted one.
    pub(crate) fn write(&self, shape: NullShape, value: impl FnOnce(&T) -> Option<Json>) -> Option<Json> {
        match self {
            Self::Set(set) => value(set),
            Self::Delete => Some(shape.to_json()),
        }
    }
}

/// The shape of the NGSI-LD Null that deletes a member (NGSI-LD clause 4.5.0).
///
/// Clause 4.5.0 replaces `null` with the URI `"urn:ngsi-ld:null"` where a string is a valid value, and with an array
/// holding that single URI where an array is required. A member whose data type is an array alone (`String[]`,
/// `KeyValuePair[]`, ...) is deleted with the array. Every other member is deleted with the URI on its own: a string,
/// a number, a boolean, an object, and a member that is a string or an array.
///
/// A member that holds strings under a Core term with no type mapping may also receive the URI as a JSON-LD value
/// object, which JSON-LD compaction writes for it under a default language or base direction (see
/// [`core_string`](crate::model::reader::core_string)); the Null of such a member takes [`NullShape::Core`] or
/// [`NullShape::CoreList`]. A member that holds an NGSI-LD Value, which may be a string among other JSON, takes
/// [`NullShape::Plain`]. Every shape is written with the bare URI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NullShape {
    /// `"urn:ngsi-ld:null"`.
    Bare,
    /// `"urn:ngsi-ld:null"`, or a value object holding it with neither a language nor a base direction, which an NGSI-LD
    /// Value reads as that string (see [`Value`](crate::model::Value)). A value object with a tag is a tagged string,
    /// and no URI.
    Plain,
    /// `["urn:ngsi-ld:null"]`.
    List,
    /// `"urn:ngsi-ld:null"`, or a value object holding it.
    Core,
    /// `["urn:ngsi-ld:null"]`, its one item also a value object holding the URI.
    CoreList,
}

impl NullShape {
    /// The NGSI-LD Null in this shape.
    pub(crate) fn to_json(self) -> Json {
        let null = Json::from(NGSI_LD_NULL.as_str());
        match self {
            Self::Bare | Self::Plain | Self::Core => null,
            Self::List | Self::CoreList => Json::Array([null].into_iter().collect()),
        }
    }

    /// Whether `json` is the NGSI-LD Null in this shape.
    fn holds(self, json: &Json) -> bool {
        match self {
            Self::Bare => is_bare_null(json),
            Self::Plain => is_plain_null(json),
            Self::List => holds_only(json, is_bare_null),
            Self::Core => is_core_null(json),
            Self::CoreList => holds_only(json, is_core_null),
        }
    }
}

/// Whether `json` is an array whose one item is the Null as `is_null` reads it.
fn holds_only(json: &Json, is_null: fn(&Json) -> bool) -> bool {
    matches!(json, Json::Array(items) if matches!(items.as_slice(), [only] if is_null(only)))
}

/// Whether `json` is the URI of the NGSI-LD Null on its own.
fn is_bare_null(json: &Json) -> bool {
    matches!(json, Json::String(text) if text.as_str() == NGSI_LD_NULL.as_str())
}

/// A member of a document a fragment changes, as its readers and writers spell it, whose NGSI-LD Null takes the shape
/// its data type needs (clause 4.5.0).
pub(crate) trait NullShaped: Copy + Into<&'static str> {
    /// The shape of the NGSI-LD Null that deletes the member.
    fn null_shape(self) -> NullShape;
}

/// Reads the change a fragment makes to one member: the NGSI-LD Null in `shape` deletes it (clause 5.4), and any other
/// value is read with `read`. The Null in the other shape is one of those values, which `read` refuses as a value of
/// the wrong shape.
pub(crate) fn read_change<T, E>(json: Json, shape: NullShape, read: impl FnOnce(Json) -> Result<T, E>) -> Result<MemberChange<T>, E> {
    if shape.holds(&json) {
        Ok(MemberChange::Delete)
    } else {
        read(json).map(MemberChange::Set)
    }
}

/// Whether a member is deleted.
pub(crate) const fn deleted<T>(change: Option<&MemberChange<T>>) -> bool {
    matches!(change, Some(MemberChange::Delete))
}

/// Deletes a member of a fragment, recording [`MemberProblem::SetAndDeleted`] when the fragment also sets it.
pub(crate) fn delete_member<T, M, P: From<MemberProblem<M>>>(slot: &mut Option<MemberChange<T>>, member: M, problems: &mut Vec<P>) {
    if matches!(slot, Some(MemberChange::Set(_))) {
        problems.push(P::from(MemberProblem::SetAndDeleted { member }));
    }
    *slot = Some(MemberChange::Delete);
}

/// Generates, on a fragment, the two methods over its optional members from one table of `Member::Variant =>
/// field` pairs after `slots:`: `deletes(&self, member) -> bool`, public, and `delete(&mut self, member, problems)`,
/// which records a member the fragment also sets as [`MemberProblem::SetAndDeleted`] of the field the member
/// converts into. The members the fragment keeps in a part of its own are listed after `delegate:`, with that
/// part's field, which provides the same two methods. The generated `match`es list every variant, so a new member
/// is one more row.
macro_rules! member_slots {
    (
        impl $(<$($param:ident $(: $bound:path)?),+>)? for $fragment:ty;
        member: $member:ident, field: $field:ty, problem: $problem:ty;
        slots: $($variant:ident => $slot:ident),+ $(,)?;
        delegate: $($delegated:ident)|+ => $part:ident;
    ) => {
        impl$(<$($param $(: $bound)?),+>)? $fragment {
            /// Whether the fragment deletes `member`.
            #[must_use]
            pub fn deletes(&self, member: $member) -> bool {
                match member {
                    $($member::$variant => $crate::model::member_change::deleted(self.$slot.as_ref()),)+
                    $($member::$delegated)|+ => self.$part.deletes($crate::seal::Seal::new(), member),
                }
            }

            /// Deletes `member`, recording a member the fragment also sets.
            fn delete(&mut self, member: $member, problems: &mut Vec<$problem>) {
                match member {
                    $($member::$variant => $crate::model::member_change::delete_member(&mut self.$slot, <$field>::from(member), problems),)+
                    $($member::$delegated)|+ => self.$part.delete($crate::seal::Seal::new(), member, problems),
                }
            }
        }
    };
    (
        impl $(<$($param:ident $(: $bound:path)?),+>)? for $fragment:ty;
        member: $member:ident, field: $field:ty, problem: $problem:ty;
        slots: $($variant:ident => $slot:ident),+ $(,)?;
    ) => {
        impl$(<$($param $(: $bound)?),+>)? $fragment {
            /// Whether the fragment deletes `member`.
            #[must_use]
            pub const fn deletes(&self, member: $member) -> bool {
                match member {
                    $($member::$variant => $crate::model::member_change::deleted(self.$slot.as_ref()),)+
                }
            }

            /// Deletes `member`, recording a member the fragment also sets.
            fn delete(&mut self, member: $member, problems: &mut Vec<$problem>) {
                match member {
                    $($member::$variant => $crate::model::member_change::delete_member(&mut self.$slot, <$field>::from(member), problems),)+
                }
            }
        }
    };
}

#[cfg(feature = "linked-data")]
impl<T: MapNames> MapNames for MemberChange<T> {
    fn map_names<M: NameMapping>(self, mapping: &M) -> Result<Self, DocumentError<M::Error>> {
        match self {
            Self::Set(value) => value.map_names(mapping).map(Self::Set),
            Self::Delete => Ok(Self::Delete),
        }
    }
}

#[cfg(test)]
mod tests;
