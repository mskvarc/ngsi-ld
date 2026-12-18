//! The equivalence of each kind of attribute and of the output-only members it adds.

use crate::{
    model::{
        Equivalent,
        GeoProperty,
        GeoPropertyOutputMembers,
        GeoValue,
        JsonProperty,
        JsonPropertyOutputMembers,
        LanguageProperty,
        LanguagePropertyOutputMembers,
        ListProperty,
        ListPropertyOutputMembers,
        ListRelationship,
        ListRelationshipOutputMembers,
        Plain,
        Property,
        PropertyOutputMembers,
        Relationship,
        RelationshipOutputMembers,
        VocabProperty,
        VocabPropertyOutputMembers,
    },
    seal::Seal,
};

/// Equivalent when the values, the shared members and the output-only members are, and the unit codes and value types
/// are equal.
impl<D: Plain> Equivalent for Property<D> {
    fn equivalent(&self, other: &Self) -> bool {
        let Property {
            value,
            unit_code,
            value_type,
            meta,
            output,
        } = self;
        value.equivalent(&other.value)
            && *unit_code == other.unit_code
            && *value_type == other.value_type
            && meta.equivalent(&other.meta)
            && D::kind_output_equivalent(Seal::new(), output, &other.output)
    }
}

/// Equivalent when the previous values are and the languages are equal.
impl Equivalent for PropertyOutputMembers {
    fn equivalent(&self, other: &Self) -> bool {
        let PropertyOutputMembers { previous_value, lang } = self;
        previous_value.equivalent(&other.previous_value) && *lang == other.lang
    }
}

/// Equivalent when the geometries, the shared members and the output-only members are, and the unit codes and value
/// types are equal.
impl<D: Plain> Equivalent for GeoProperty<D> {
    fn equivalent(&self, other: &Self) -> bool {
        let GeoProperty {
            value,
            unit_code,
            value_type,
            meta,
            output,
        } = self;
        value.equivalent(&other.value)
            && *unit_code == other.unit_code
            && *value_type == other.value_type
            && meta.equivalent(&other.meta)
            && D::kind_output_equivalent(Seal::new(), output, &other.output)
    }
}

/// Two geometries, or the NGSI-LD Null of two deleted `GeoProperty` attributes.
impl Equivalent for GeoValue {
    fn equivalent(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Geometry(geometry), Self::Geometry(other)) => geometry.equivalent(other),
            (Self::Null, Self::Null) => true,
            (Self::Geometry(_), Self::Null) | (Self::Null, Self::Geometry(_)) => false,
        }
    }
}

/// Equivalent when the previous geometries are.
impl Equivalent for GeoPropertyOutputMembers {
    fn equivalent(&self, other: &Self) -> bool {
        let GeoPropertyOutputMembers { previous_value } = self;
        previous_value.equivalent(&other.previous_value)
    }
}

/// Equivalent when the language maps, the shared members and the output-only members are, and the value types are
/// equal.
impl<D: Plain> Equivalent for LanguageProperty<D> {
    fn equivalent(&self, other: &Self) -> bool {
        let LanguageProperty {
            language_map,
            value_type,
            meta,
            output,
        } = self;
        language_map.equivalent(&other.language_map)
            && *value_type == other.value_type
            && meta.equivalent(&other.meta)
            && D::kind_output_equivalent(Seal::new(), output, &other.output)
    }
}

/// Equivalent when the previous language maps are.
impl Equivalent for LanguagePropertyOutputMembers {
    fn equivalent(&self, other: &Self) -> bool {
        let LanguagePropertyOutputMembers { previous_language_map } = self;
        previous_language_map.equivalent(&other.previous_language_map)
    }
}

/// Equivalent when the vocabs, the shared members and the output-only members are, and the value types are equal.
impl<D: Plain> Equivalent for VocabProperty<D> {
    fn equivalent(&self, other: &Self) -> bool {
        let VocabProperty {
            vocab,
            value_type,
            meta,
            output,
        } = self;
        vocab.equivalent(&other.vocab)
            && *value_type == other.value_type
            && meta.equivalent(&other.meta)
            && D::kind_output_equivalent(Seal::new(), output, &other.output)
    }
}

/// Equivalent when the previous vocabs are.
impl Equivalent for VocabPropertyOutputMembers {
    fn equivalent(&self, other: &Self) -> bool {
        let VocabPropertyOutputMembers { previous_vocab } = self;
        previous_vocab.equivalent(&other.previous_vocab)
    }
}

/// Equivalent when the value lists are, in order, and so are the shared members and the output-only members, and the
/// unit codes and value types are equal.
impl<D: Plain> Equivalent for ListProperty<D> {
    fn equivalent(&self, other: &Self) -> bool {
        let ListProperty {
            value_list,
            unit_code,
            value_type,
            meta,
            output,
        } = self;
        value_list.equivalent(&other.value_list)
            && *unit_code == other.unit_code
            && *value_type == other.value_type
            && meta.equivalent(&other.meta)
            && D::kind_output_equivalent(Seal::new(), output, &other.output)
    }
}

/// Equivalent when the previous value lists are, in order.
impl Equivalent for ListPropertyOutputMembers {
    fn equivalent(&self, other: &Self) -> bool {
        let ListPropertyOutputMembers { previous_value_list } = self;
        previous_value_list.equivalent(&other.previous_value_list)
    }
}

/// Equivalent when the JSON, the shared members and the output-only members are, and the value types are equal.
impl<D: Plain> Equivalent for JsonProperty<D> {
    fn equivalent(&self, other: &Self) -> bool {
        let JsonProperty {
            json,
            value_type,
            meta,
            output,
        } = self;
        json.equivalent(&other.json)
            && *value_type == other.value_type
            && meta.equivalent(&other.meta)
            && D::kind_output_equivalent(Seal::new(), output, &other.output)
    }
}

/// Equivalent when the previous JSON is.
impl Equivalent for JsonPropertyOutputMembers {
    fn equivalent(&self, other: &Self) -> bool {
        let JsonPropertyOutputMembers { previous_json } = self;
        previous_json.equivalent(&other.previous_json)
    }
}

/// Equivalent when the objects, the object types, the shared members and the output-only members are.
impl<D: Plain> Equivalent for Relationship<D> {
    fn equivalent(&self, other: &Self) -> bool {
        let Relationship {
            object,
            object_type,
            meta,
            output,
        } = self;
        object.equivalent(&other.object)
            && D::member(Seal::new(), object_type).equivalent(&D::member(Seal::new(), &other.object_type))
            && meta.equivalent(&other.meta)
            && D::kind_output_equivalent(Seal::new(), output, &other.output)
    }
}

/// Equivalent when the previous objects and the linked entities are.
impl Equivalent for RelationshipOutputMembers {
    fn equivalent(&self, other: &Self) -> bool {
        let RelationshipOutputMembers { previous_object, entity } = self;
        previous_object.equivalent(&other.previous_object) && entity.equivalent(&other.entity)
    }
}

/// Equivalent when the object lists are equal, in order, and the object types, the shared members and the output-only
/// members are equivalent.
impl<D: Plain> Equivalent for ListRelationship<D> {
    fn equivalent(&self, other: &Self) -> bool {
        let ListRelationship {
            object_list,
            object_type,
            meta,
            output,
        } = self;
        *object_list == other.object_list
            && D::member(Seal::new(), object_type).equivalent(&D::member(Seal::new(), &other.object_type))
            && meta.equivalent(&other.meta)
            && D::kind_output_equivalent(Seal::new(), output, &other.output)
    }
}

/// Equivalent when the previous object lists are equal, in order, and the linked entities are equivalent, in the order
/// of the object list.
impl Equivalent for ListRelationshipOutputMembers {
    fn equivalent(&self, other: &Self) -> bool {
        let ListRelationshipOutputMembers {
            previous_object_list,
            entity_list,
        } = self;
        *previous_object_list == other.previous_object_list && entity_list.equivalent(&other.entity_list)
    }
}
