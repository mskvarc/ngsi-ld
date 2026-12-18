//! The equivalence of entities.

use crate::{
    model::{Completeness, Entity, EntityDirection, EntityOutputMembers, Equivalent, Plain},
    seal::Seal,
};

/// Two entities are equivalent when they have the same `id` and `@context`, and their types, scopes, expiry,
/// attributes and output-only members are equivalent.
impl<D: EntityDirection + Plain, C: Completeness> Equivalent for Entity<D, C> {
    fn equivalent(&self, other: &Self) -> bool {
        let Entity {
            id,
            entity_type,
            scope,
            expires_at,
            attributes,
            output,
            context,
        } = self;
        *id == other.id
            && C::get(Seal::new(), entity_type).equivalent(&C::get(Seal::new(), &other.entity_type))
            && scope.equivalent(&other.scope)
            && expires_at.equivalent(&other.expires_at)
            && attributes.equivalent(&other.attributes)
            && output.equivalent(&other.output)
            && *context == other.context
    }
}

/// Equivalent when the system timestamps are.
impl Equivalent for EntityOutputMembers {
    fn equivalent(&self, other: &Self) -> bool {
        let EntityOutputMembers {
            created_at,
            modified_at,
            deleted_at,
        } = self;
        created_at.equivalent(&other.created_at) && modified_at.equivalent(&other.modified_at) && deleted_at.equivalent(&other.deleted_at)
    }
}
