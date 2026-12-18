//! The equivalence of entities in the simplified representation.

use crate::{
    model::{Completeness, Equivalent, SimplifiedEntity, SimplifiedValue, equivalence::same_entries},
    seal::Seal,
};

/// Two simplified values are equivalent when they are of the same kind and equivalent as that kind: the instances of a
/// `dataset` by `datasetId`, whatever their order.
impl Equivalent for SimplifiedValue {
    fn equivalent(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Value(value), Self::Value(other)) => value.equivalent(other),
            (Self::Geometry(geometry), Self::Geometry(other)) => geometry.equivalent(other),
            (Self::LanguageMap(map), Self::LanguageMap(other)) => map.equivalent(other),
            (Self::Vocab(vocab), Self::Vocab(other)) => vocab.equivalent(other),
            (Self::Json(json), Self::Json(other)) => json.equivalent(other),
            (Self::Dataset(instances), Self::Dataset(others)) => same_entries(instances, others),
            (
                Self::Value(_) | Self::Geometry(_) | Self::LanguageMap(_) | Self::Vocab(_) | Self::Json(_) | Self::Dataset(_),
                Self::Value(_) | Self::Geometry(_) | Self::LanguageMap(_) | Self::Vocab(_) | Self::Json(_) | Self::Dataset(_),
            ) => false,
        }
    }
}

/// Two simplified entities are equivalent when they have the same `id` and `@context`, and their types, scopes and
/// attribute values are equivalent.
impl<C: Completeness> Equivalent for SimplifiedEntity<C> {
    fn equivalent(&self, other: &Self) -> bool {
        let SimplifiedEntity {
            id,
            entity_type,
            scope,
            attributes,
            context,
        } = self;
        *id == other.id
            && C::get(Seal::new(), entity_type).equivalent(&C::get(Seal::new(), &other.entity_type))
            && scope.equivalent(&other.scope)
            && same_entries(attributes, &other.attributes)
            && *context == other.context
    }
}
