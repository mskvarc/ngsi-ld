//! Reading the members of entities that every representation shares: entity ids, the values of `GeoProperty` attributes,
//! the attributes named by Core terms and the identifying members a projection may leave out. The normalized and
//! concise readers and the simplified reader all go through these, and through the readers of
//! [`model::reader`](crate::model::reader).

use crate::{
    model::{
        AttributeName,
        Completeness,
        DocumentError,
        EntityId,
        GeoValue,
        MemberError,
        attribute::attributes::holds_geometries,
        reader::{bare_core_string, identifier, required},
    },
    seal::Seal,
};
use jstrict::Value as Json;
use std::fmt::Debug;

/// Reads an entity id.
pub(crate) fn entity_id(json: Json, member: &'static str) -> Result<EntityId, DocumentError> {
    identifier(json, member)
}

/// The value of the attribute `name`, or each item of an array value, as it is read.
///
/// `location`, `observationSpace` and `operationSpace` are Core terms with no type mapping, so JSON-LD compaction under a
/// default language or base direction writes a string they hold as a value object (NGSI-LD clause 5.5.7, JSON-LD 1.1
/// API section 6.3.2). That string is the NGSI-LD Null of a deleted attribute (clause 5.8.6) or, in the simplified
/// representation, a geometry written as a string (clause 4.7.2); it is read as the bare string. Any other name is a
/// user term, whose value is read as written.
pub(crate) fn core_attribute_value(name: &AttributeName, json: Json) -> Json {
    if !holds_geometries(name) {
        return json;
    }
    match json {
        Json::Array(items) => Json::Array(items.into_vec().into_iter().map(bare_core_string).collect()),
        other @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Object(_)) => bare_core_string(other),
    }
}

/// Reads the value of a `GeoProperty`.
pub(crate) fn geo_value(json: &Json) -> Result<GeoValue, DocumentError> {
    GeoValue::from_json(json).map_err(|source| DocumentError::top(MemberError::Geometry { source }.into()))
}

/// Takes an identifying member of an entity (`id` or `type`), which a complete entity requires and a projected
/// one may lack (clause 4.21).
pub(crate) fn identifying<C: Completeness, T: Debug + Clone + PartialEq + Eq + Send + Sync>(
    slot: Option<T>,
    member: &'static str,
) -> Result<C::Member<T>, DocumentError> {
    required(C::from_read(Seal::new(), slot), member)
}
