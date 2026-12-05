//! The optional members of a subscription (NGSI-LD Table 5.2.12-1), named once: a fragment sets or deletes them, and
//! the readers and writers of subscriptions spell them through [`SubscriptionMember`].

use crate::model::member_change::{NullShape, NullShaped};

/// An optional member of a subscription, which a fragment may set or delete.
///
/// NGSI-LD Table 5.2.12-1 defines the members; they are ordered as the canonical form writes them.
///
/// `id` and `type` cannot be changed, and `notification` can be replaced but not removed, so none of them is a
/// variant. `temporalQ` belongs to a Context Source Registration Subscription only (Table 5.2.12-1), so a fragment of an
/// entity subscription refuses to delete it.
///
/// ```
/// use ngsi_ld::subscription::SubscriptionMember;
///
/// assert_eq!(
///     SubscriptionMember::WatchedAttributes.to_string(),
///     "watchedAttributes"
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, strum::Display, strum::EnumString, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "camelCase")]
#[non_exhaustive]
pub enum SubscriptionMember {
    /// `subscriptionName`.
    SubscriptionName,
    /// `description`.
    Description,
    /// `entities`.
    Entities,
    /// `watchedAttributes`.
    WatchedAttributes,
    /// `notificationTrigger`.
    NotificationTrigger,
    /// `timeInterval`.
    TimeInterval,
    /// `throttling`.
    Throttling,
    /// `q`.
    Q,
    /// `geoQ`.
    GeoQ,
    /// `scopeQ`.
    ScopeQ,
    /// `temporalQ`.
    TemporalQ,
    /// `csf`.
    Csf,
    /// `datasetId`.
    DatasetId,
    /// `lang`.
    Lang,
    /// `expandValues`.
    ExpandValues,
    /// `jsonKeys`.
    JsonKeys,
    /// `localOnly`.
    LocalOnly,
    /// `splitEntities`.
    SplitEntities,
    /// `isActive`.
    IsActive,
    /// `expiresAt`.
    ExpiresAt,
    /// `jsonldContext`.
    JsonldContext,
    /// `ngsildConformance`.
    NgsildConformance,
}

impl NullShaped for SubscriptionMember {
    /// The members Table 5.2.12-1 types as an array alone are deleted with the array Null of clause 4.5.0. Every member
    /// whose Core term has no type mapping also takes the Null as a value object; `watchedAttributes` maps to `@vocab`,
    /// `datasetId` to `@id` and `expiresAt` to `DateTime`.
    fn null_shape(self) -> NullShape {
        match self {
            Self::WatchedAttributes | Self::DatasetId => NullShape::List,
            Self::Entities | Self::NotificationTrigger => NullShape::CoreList,
            Self::SubscriptionName
            | Self::Description
            | Self::TimeInterval
            | Self::Throttling
            | Self::Q
            | Self::GeoQ
            | Self::ScopeQ
            | Self::TemporalQ
            | Self::Csf
            | Self::Lang
            | Self::ExpandValues
            | Self::JsonKeys
            | Self::LocalOnly
            | Self::SplitEntities
            | Self::IsActive
            | Self::JsonldContext
            | Self::NgsildConformance => NullShape::Core,
            Self::ExpiresAt => NullShape::Bare,
        }
    }
}

/// A mandatory member of a subscription (Table 5.2.12-1): those [`SubscriptionMember`] leaves out, as the readers
/// and writers spell them. The table closes the set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, strum::EnumString, strum::IntoStaticStr)]
#[strum(serialize_all = "camelCase")]
pub(crate) enum SubscriptionMandatoryMember {
    /// `id`.
    Id,
    /// `type`.
    Type,
    /// `notification`.
    Notification,
}

/// A member of the notification parameters.
///
/// It is spelled as the readers and writers spell it and as a problem names it (NGSI-LD Table 5.2.14.1-1).
///
/// The enum is `#[non_exhaustive]`: later versions of the specification add members to the table.
///
/// ```
/// use ngsi_ld::subscription::NotificationMember;
///
/// assert_eq!(NotificationMember::JoinLevel.to_string(), "joinLevel");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, strum::Display, strum::EnumString, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "camelCase")]
#[non_exhaustive]
pub enum NotificationMember {
    /// `attributes`.
    Attributes,
    /// `sysAttrs`.
    SysAttrs,
    /// `format`.
    Format,
    /// `showChanges`.
    ShowChanges,
    /// `pick`.
    Pick,
    /// `omit`.
    Omit,
    /// `join`.
    Join,
    /// `joinLevel`.
    JoinLevel,
    /// `endpoint`.
    Endpoint,
    /// `status`.
    Status,
    /// `timesSent`.
    TimesSent,
    /// `timesFailed`.
    TimesFailed,
    /// `lastNotification`.
    LastNotification,
    /// `lastFailure`.
    LastFailure,
    /// `lastSuccess`.
    LastSuccess,
}

/// A member of an endpoint.
///
/// It is spelled as the readers and writers spell it and as a problem names it (NGSI-LD Table 5.2.15-1).
///
/// The enum is `#[non_exhaustive]`: later versions of the specification add members to the table.
///
/// ```
/// use ngsi_ld::subscription::EndpointMember;
///
/// assert_eq!(EndpointMember::ReceiverInfo.to_string(), "receiverInfo");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, strum::Display, strum::EnumString, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "camelCase")]
#[non_exhaustive]
pub enum EndpointMember {
    /// `uri`.
    Uri,
    /// `accept`.
    Accept,
    /// `timeout`.
    Timeout,
    /// `cooldown`.
    Cooldown,
    /// `receiverInfo`.
    ReceiverInfo,
    /// `notifierInfo`.
    NotifierInfo,
}

/// A member a subscription problem names, displayed as the member's own name.
///
/// It is a member of the subscription, of its notification parameters, or of their endpoint.
///
/// The enum is exhaustive: a subscription has no other part.
///
/// ```
/// use ngsi_ld::subscription::{EndpointMember, SubscriptionField};
///
/// assert_eq!(
///     SubscriptionField::from(EndpointMember::Uri).to_string(),
///     "uri"
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, derive_more::Display, derive_more::From)]
pub enum SubscriptionField {
    /// A member of the subscription (Table 5.2.12-1).
    Subscription(SubscriptionMember),
    /// A member of the notification parameters (Table 5.2.14.1-1).
    Notification(NotificationMember),
    /// A member of the endpoint (Table 5.2.15-1).
    Endpoint(EndpointMember),
}
