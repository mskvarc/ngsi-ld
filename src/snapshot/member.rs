//! The members of a snapshot a fragment changes (NGSI-LD Table 5.2.41-1), named once: a fragment sets or deletes
//! them, and the readers and writers of snapshots spell them through [`SnapshotMember`].

use crate::{
    model::member_change::{NullShape, NullShaped},
    snapshot::QueryMember,
};

/// A member of a snapshot a fragment may set or delete.
///
/// NGSI-LD Table 5.2.41-1 defines the members; they are in the order the canonical form writes them.
///
/// ```
/// use ngsi_ld::snapshot::SnapshotMember;
///
/// assert_eq!(
///     SnapshotMember::SnapshotLifetime.to_string(),
///     "snapshotLifetime"
/// );
/// ```
///
/// The enum is `#[non_exhaustive]`: later versions of the specification may add members to the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, strum::Display, strum::EnumString, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "camelCase")]
#[non_exhaustive]
pub enum SnapshotMember {
    /// `snapshotLifetime`.
    SnapshotLifetime,
    /// `snapshotPriority`.
    SnapshotPriority,
    /// `endpoint`.
    Endpoint,
    /// `receiverInfo`.
    ReceiverInfo,
}

impl NullShaped for SnapshotMember {
    /// `receiverInfo`, which Table 5.2.41-1 types as an array alone, is deleted with the array Null of clause 4.5.0.
    /// The Core term of each member has no type mapping, so each also takes the Null as a value object.
    fn null_shape(self) -> NullShape {
        match self {
            Self::ReceiverInfo => NullShape::CoreList,
            Self::SnapshotLifetime | Self::SnapshotPriority | Self::Endpoint => NullShape::Core,
        }
    }
}

/// A member a snapshot problem names, displayed as the member's own name.
///
/// It is a member of the snapshot or of one of the queries it holds.
///
/// The enum is exhaustive: a snapshot has no other part.
///
/// ```
/// use ngsi_ld::snapshot::{QueryMember, SnapshotField};
///
/// assert_eq!(
///     SnapshotField::from(QueryMember::JoinLevel).to_string(),
///     "joinLevel"
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, derive_more::Display, derive_more::From)]
pub enum SnapshotField {
    /// A member of the snapshot (Table 5.2.41-1).
    Snapshot(SnapshotMember),
    /// A member of a query the snapshot holds (Table 5.2.23-1).
    Query(QueryMember),
}
