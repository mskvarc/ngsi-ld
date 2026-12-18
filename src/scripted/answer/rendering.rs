//! How an answer writes the entities an operation reads in the representation it asks for, and where the body it
//! writes can carry its `@context`.

use crate::{
    http::operation::{Aggregated, GeoJson, NormalizedTemporal, Simplified, SimplifiedTemporal, entity_format::EntityFormat},
    model::{
        Complete,
        Completeness,
        Context,
        Entity,
        Feature,
        Lossless,
        Output,
        Projected,
        RawJson,
        SimplifiedEntity,
        evolution::{AggregatedTemporalEntity, SimplifiedTemporalEntity, TemporalEntity},
        feature::collection_object,
        representation::entity_object,
    },
    scripted::answer::{context::Compacted, encoded::Unencodable},
};

/// An entity an operation reads in the representation `F` asks for, written as the operation reads it.
pub(super) trait Rendered<F: Copy>: Sized {
    /// Writes one entity.
    fn render_one(&self, format: F) -> Compacted;

    /// Writes a list of entities whose `@context` as a whole is `context`: a JSON array of documents, which has no
    /// member for it, unless the representation says otherwise, and refuses a list the representation cannot hold.
    fn render_list(items: &[Self], _context: Option<&Context>, format: F) -> Result<Compacted, Unencodable> {
        Ok(Compacted::Documents(RawJson::array(
            items.iter().map(|item| item.render_one(format).into_json()),
        )))
    }
}

impl Rendered<Lossless> for Entity<Output> {
    fn render_one(&self, format: Lossless) -> Compacted {
        Compacted::Documents(self.render(EntityFormat::<Complete>::representation(format)))
    }
}

impl Rendered<Lossless> for Entity<Output, Projected> {
    fn render_one(&self, format: Lossless) -> Compacted {
        Compacted::Documents(self.render(EntityFormat::<Projected>::representation(format)))
    }
}

impl<C: Completeness> Rendered<Simplified> for SimplifiedEntity<C> {
    fn render_one(&self, _: Simplified) -> Compacted {
        Compacted::Documents(self.render())
    }
}

/// A Feature carries its own `@context` (Table 5.2.29-1), and a list of Features is a `FeatureCollection`, which
/// carries the `@context` of the list, its Features none of their own (clause 4.5.16.3).
impl Rendered<GeoJson<'_, Lossless>> for Feature<Entity<Output>> {
    fn render_one(&self, format: GeoJson<'_, Lossless>) -> Compacted {
        Compacted::GeoJson(self.render(format.form))
    }

    fn render_list(items: &[Self], context: Option<&Context>, format: GeoJson<'_, Lossless>) -> Result<Compacted, Unencodable> {
        Compacted::feature_collection(collection_object(items, context, |entity| entity_object(entity, format.form)))
    }
}

/// A Feature carries its own `@context` (Table 5.2.29-1), and a list of Features is a `FeatureCollection`, which
/// carries the `@context` of the list, its Features none of their own (clauses 4.5.16.3 and 4.5.17.2).
impl Rendered<GeoJson<'_, Simplified>> for Feature<SimplifiedEntity> {
    fn render_one(&self, _: GeoJson<'_, Simplified>) -> Compacted {
        Compacted::GeoJson(self.render())
    }

    fn render_list(items: &[Self], context: Option<&Context>, _: GeoJson<'_, Simplified>) -> Result<Compacted, Unencodable> {
        Compacted::feature_collection(collection_object(items, context, SimplifiedEntity::to_object))
    }
}

impl<C: Completeness> Rendered<NormalizedTemporal> for TemporalEntity<Output, C> {
    fn render_one(&self, _: NormalizedTemporal) -> Compacted {
        Compacted::Documents(self.render(Lossless::Normalized))
    }
}

impl<C: Completeness> Rendered<SimplifiedTemporal> for SimplifiedTemporalEntity<C> {
    fn render_one(&self, _: SimplifiedTemporal) -> Compacted {
        Compacted::Documents(self.render())
    }
}

impl<C: Completeness> Rendered<Aggregated> for AggregatedTemporalEntity<C> {
    fn render_one(&self, _: Aggregated) -> Compacted {
        Compacted::Documents(self.render())
    }
}
