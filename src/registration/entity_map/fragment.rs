//! Entity map fragments (NGSI-LD clauses 5.2.39 and 5.14.2): the changes Update `EntityMap` applies to a map.

use crate::{
    model::{DateTime, RawJson},
    registration::entity_map::ENTITY_MAP_TYPE,
};
use jstrict::{Object, Value as Json};

/// The changes Update `EntityMap` applies to an entity map.
///
/// NGSI-LD clauses 5.2.39 and 5.14.2.
///
/// A partial update "only changes the elements provided" (clause 5.14.2.1), and the expiry is the one member of
/// Table 5.2.39-1 a client can change: `entityMap` and `linkedMaps` are output-only and a broker ignores them
/// (clause 5.14.2.4). An empty fragment changes nothing.
///
/// It is the body of Update `EntityMap` (Table 6.32.3.2-1), written with `"type": "EntityMap"` and without `id`: the
/// binding names the map.
///
/// ```
/// use ngsi_ld::registration::EntityMapFragment;
///
/// let fragment = EntityMapFragment::new("2030-01-01T00:00:00Z".parse()?);
/// assert_eq!(
///     fragment.render().to_string(),
///     r#"{"type":"EntityMap","expiresAt":"2030-01-01T00:00:00Z"}"#
/// );
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct EntityMapFragment {
    /// `expiresAt`: the new expiry, when the fragment moves it.
    pub expires_at: Option<DateTime>,
}

impl EntityMapFragment {
    /// The fragment that moves the expiry of the map to `expires_at`.
    #[must_use]
    pub const fn new(expires_at: DateTime) -> EntityMapFragment {
        EntityMapFragment { expires_at: Some(expires_at) }
    }

    /// Writes the fragment: `type`, then `expiresAt` when the fragment moves the expiry.
    #[must_use]
    pub fn render(&self) -> RawJson {
        RawJson::from_json(Json::Object(self.to_object()))
    }

    /// Writes the fragment without an `@context`, which the request pipeline delivers (clause 6.3.5).
    pub(crate) fn to_object(&self) -> Object {
        let mut object = Object::new();
        object.push("type".into(), Json::from(ENTITY_MAP_TYPE));
        if let Some(expires_at) = &self.expires_at {
            object.push("expiresAt".into(), Json::from(expires_at.to_string()));
        }
        object
    }
}

#[cfg(test)]
mod tests;
