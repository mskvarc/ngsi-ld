//! The equivalence of attributes: the members every kind shares, the instances of one attribute and the attributes of
//! an entity or of an attribute.

use crate::{
    model::{Attribute, AttributeMeta, AttributeOutputMembers, Attributes, DatasetId, Equivalent, InstanceKey, Instances, Plain, Proof, nesting::grow},
    seal::Seal,
};

/// Two sets of shared members are equivalent when their timestamps, digital signatures, sub-attributes and
/// output-only members are, and they name the same instance: no `datasetId` and `"datasetId": "@none"` both name the
/// default instance (clause 4.5.5).
impl<D: Plain> Equivalent for AttributeMeta<D> {
    fn equivalent(&self, other: &Self) -> bool {
        let AttributeMeta {
            dataset_id,
            observed_at,
            expires_at,
            proof,
            attributes,
            output,
        } = self;
        DatasetId::of_named(dataset_id.as_ref()) == DatasetId::of_named(other.dataset_id.as_ref())
            && D::member(Seal::new(), observed_at).equivalent(&D::member(Seal::new(), &other.observed_at))
            && D::member(Seal::new(), expires_at).equivalent(&D::member(Seal::new(), &other.expires_at))
            && proof.equivalent(&other.proof)
            && attributes.equivalent(&other.attributes)
            && output.equivalent(&other.output)
    }
}

/// Two digital signatures are equivalent when they seal the same entity and their Properties are equivalent.
impl<D: Plain> Equivalent for Proof<D> {
    fn equivalent(&self, other: &Self) -> bool {
        let Proof {
            entity_id_sealed,
            entity_type_sealed,
            property,
        } = self;
        *entity_id_sealed == other.entity_id_sealed && entity_type_sealed.equivalent(&other.entity_type_sealed) && property.equivalent(&other.property)
    }
}

/// Two sets of output-only members are equivalent when their timestamps are and they name the same instance.
impl Equivalent for AttributeOutputMembers {
    fn equivalent(&self, other: &Self) -> bool {
        let AttributeOutputMembers {
            created_at,
            modified_at,
            deleted_at,
            instance_id,
        } = self;
        created_at.equivalent(&other.created_at)
            && modified_at.equivalent(&other.modified_at)
            && deleted_at.equivalent(&other.deleted_at)
            && *instance_id == other.instance_id
    }
}

/// Two attributes are equivalent when they are of the same kind and equivalent as that kind.
impl<D: Plain> Equivalent for Attribute<D> {
    fn equivalent(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Property(attribute), Self::Property(other)) => attribute.equivalent(other),
            (Self::GeoProperty(attribute), Self::GeoProperty(other)) => attribute.equivalent(other),
            (Self::LanguageProperty(attribute), Self::LanguageProperty(other)) => attribute.equivalent(other),
            (Self::VocabProperty(attribute), Self::VocabProperty(other)) => attribute.equivalent(other),
            (Self::ListProperty(attribute), Self::ListProperty(other)) => attribute.equivalent(other),
            (Self::JsonProperty(attribute), Self::JsonProperty(other)) => attribute.equivalent(other),
            (Self::Relationship(attribute), Self::Relationship(other)) => attribute.equivalent(other),
            (Self::ListRelationship(attribute), Self::ListRelationship(other)) => attribute.equivalent(other),
            (
                Self::Property(_)
                | Self::GeoProperty(_)
                | Self::LanguageProperty(_)
                | Self::VocabProperty(_)
                | Self::ListProperty(_)
                | Self::JsonProperty(_)
                | Self::Relationship(_)
                | Self::ListRelationship(_),
                Self::Property(_)
                | Self::GeoProperty(_)
                | Self::LanguageProperty(_)
                | Self::VocabProperty(_)
                | Self::ListProperty(_)
                | Self::JsonProperty(_)
                | Self::Relationship(_)
                | Self::ListRelationship(_),
            ) => false,
        }
    }
}

/// Two sets of instances are equivalent when each instance of one is equivalent to the instance of the other that has
/// the same `datasetId`, whatever their order (clause 4.5.5).
impl<T: Equivalent + InstanceKey> Equivalent for Instances<T> {
    fn equivalent(&self, other: &Self) -> bool {
        self.len() == other.len()
            && self
                .iter()
                .all(|instance| other.paired(instance).is_some_and(|paired| instance.equivalent(paired)))
    }
}

/// Two sets of attributes are equivalent when they hold the same names with equivalent instances, whatever their
/// order.
// Every level of nesting, sub-attributes and inline linked entities alike, passes through here, so each is compared on
// a stack that grows with the depth.
impl<D: Plain> Equivalent for Attributes<D> {
    fn equivalent(&self, other: &Self) -> bool {
        grow(|| {
            self.len() == other.len()
                && self
                    .iter()
                    .all(|(name, instances)| other.get(name).is_some_and(|others| instances.equivalent(others)))
        })
    }
}
