//! The operations a script answers: every operation of the crate, each tied to the writer of its outcome.

use crate::{
    http::operation::{LocalScopeOperation, OnSnapshot, Operation, SnapshotOperation, WithLocality},
    scripted::answer::encoded::{EncodedAnswer, Unencodable},
    seal::Seal,
};

/// An operation a script answers.
///
/// It ties the outcome of the operation to the writer of its answer, the inverse of how the operation reads the
/// outcome (see [`Answer::outcome`](crate::scripted::Answer::outcome)), so an
/// [`Expectation`](crate::scripted::Expectation) is answered only with an outcome of its own operation: answering Query
/// Entities with the outcome of Create Entity does not compile.
///
/// Every operation of [`http::operation`](crate::http::operation) implements it, and so do [`Head`], [`WithLocality`]
/// and [`OnSnapshot`] of an operation that does.
///
/// The trait is sealed: its implementors are the operations of the crate.
///
/// [`Head`]: crate::http::operation::Head
pub trait Answerable: Operation {
    /// Writes `outcome` as the response the operation reads it from.
    #[doc(hidden)]
    fn encode_outcome(&self, seal: Seal, outcome: &Self::Outcome) -> Result<EncodedAnswer, Unencodable>;
}

// An operation limited to local scope is answered as the operation itself (clause 6.3.18).
impl<O: LocalScopeOperation + Answerable> Answerable for WithLocality<'_, O> {
    fn encode_outcome(&self, seal: Seal, outcome: &O::Outcome) -> Result<EncodedAnswer, Unencodable> {
        self.operation.encode_outcome(seal, outcome)
    }
}

// An operation aimed at a snapshot is answered as the operation itself (clause 6.3.22).
impl<O: SnapshotOperation + Answerable> Answerable for OnSnapshot<'_, O> {
    fn encode_outcome(&self, seal: Seal, outcome: &O::Outcome) -> Result<EncodedAnswer, Unencodable> {
        self.operation.encode_outcome(seal, outcome)
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        http::operation::{
            AddContext,
            AddTemporalAttributes,
            Aggregated,
            AppendAttributes,
            BatchCreate,
            BatchDelete,
            BatchMerge,
            BatchUpdate,
            BatchUpsert,
            CloneSnapshot,
            CreateEntity,
            CreateEntityMap,
            CreateOrUpdateSimplifiedTemporalEvolution,
            CreateOrUpdateTemporalEvolution,
            CreateSnapshot,
            CreateSubscription,
            CreateTemporalEntityMap,
            DeleteAttribute,
            DeleteAttributeInstance,
            DeleteContext,
            DeleteEntity,
            DeleteEntityMap,
            DeleteRegistration,
            DeleteSnapshot,
            DeleteSubscription,
            DeleteTemporalAttribute,
            DeleteTemporalEvolution,
            Flattened,
            GeoJson,
            Head,
            InlineJoin,
            IntervalRequest,
            ListContextDetails,
            ListContexts,
            MergeEntity,
            MergeSimplifiedEntity,
            ModifyAttributeInstance,
            NormalizedTemporal,
            OnSnapshot,
            PageRequest,
            PartialAttributeUpdate,
            PurgeEntities,
            PurgeSnapshots,
            QueryEntities,
            QueryRegistrations,
            QuerySubscriptions,
            QueryTemporalEvolution,
            RegisterContextSource,
            ReplaceAttribute,
            ReplaceEntity,
            RetrieveAttribute,
            RetrieveAttributeDetails,
            RetrieveAttributeInfo,
            RetrieveAttributeValue,
            RetrieveAttributes,
            RetrieveEntity,
            RetrieveEntityMap,
            RetrieveEntityTypeDetails,
            RetrieveEntityTypeInfo,
            RetrieveEntityTypes,
            RetrieveRegistration,
            RetrieveSnapshot,
            RetrieveSourceIdentity,
            RetrieveSubscription,
            RetrieveTemporalEvolution,
            ServeContext,
            ServeContextDetails,
            ServeContextWithCore,
            SetAttributeValue,
            Simplified,
            SimplifiedTemporal,
            UpdateAttributes,
            UpdateEntityMap,
            UpdateRegistration,
            UpdateSnapshot,
            UpdateSubscription,
            WithLocality,
        },
        model::{
            Complete,
            Entity,
            Feature,
            Lossless,
            Output,
            Projected,
            SimplifiedEntity,
            evolution::{AggregatedTemporalEntity, SimplifiedTemporalEntity, TemporalEntity},
        },
        registration::CSourceRegistration,
        scripted::Answerable,
        subscription::{EntitySubscription, RegistrationSubscription, Subscription},
    };

    /// Compiles only for an operation a script answers.
    const fn answerable<O: Answerable>() {}

    /// Compiles only when the entity operations are answerable: Retrieve and Query Entities in each representation,
    /// join and completeness, the pages a query links, and the others.
    #[test]
    fn every_entity_operation_is_answerable() {
        answerable::<CreateEntity<'static>>();
        answerable::<RetrieveEntity<'static, Lossless>>();
        answerable::<RetrieveEntity<'static, Simplified>>();
        answerable::<RetrieveEntity<'static, Lossless, Flattened>>();
        answerable::<RetrieveEntity<'static, Simplified, Flattened>>();
        answerable::<RetrieveEntity<'static, Lossless, Option<InlineJoin>, Projected>>();
        answerable::<RetrieveEntity<'static, Simplified, Option<InlineJoin>, Projected>>();
        answerable::<RetrieveEntity<'static, Lossless, Flattened, Projected>>();
        answerable::<RetrieveEntity<'static, Simplified, Flattened, Projected>>();
        answerable::<RetrieveEntity<'static, GeoJson<'static, Lossless>>>();
        answerable::<RetrieveEntity<'static, GeoJson<'static, Simplified>>>();
        answerable::<QueryEntities<'static, Lossless>>();
        answerable::<QueryEntities<'static, Simplified>>();
        answerable::<QueryEntities<'static, Lossless, Projected>>();
        answerable::<QueryEntities<'static, Simplified, Projected>>();
        answerable::<QueryEntities<'static, GeoJson<'static, Lossless>>>();
        answerable::<QueryEntities<'static, GeoJson<'static, Simplified>>>();
        answerable::<PageRequest<'static, Entity<Output>>>();
        answerable::<PageRequest<'static, SimplifiedEntity>>();
        answerable::<PageRequest<'static, Entity<Output, Projected>>>();
        answerable::<PageRequest<'static, SimplifiedEntity<Projected>>>();
        answerable::<PageRequest<'static, Feature<Entity<Output>>>>();
        answerable::<PageRequest<'static, Feature<SimplifiedEntity>>>();
        answerable::<PageRequest<'static, Subscription<Output>>>();
        answerable::<PageRequest<'static, Subscription<Output, RegistrationSubscription>>>();
        answerable::<PageRequest<'static, CSourceRegistration<Output>>>();
        answerable::<ReplaceEntity<'static>>();
        answerable::<MergeEntity<'static>>();
        answerable::<MergeEntity<'static, Complete>>();
        answerable::<MergeSimplifiedEntity<'static>>();
        answerable::<DeleteEntity<'static>>();
        answerable::<PurgeEntities<'static>>();
    }

    /// Compiles only when the attribute and batch operations are answerable.
    #[test]
    fn every_attribute_and_batch_operation_is_answerable() {
        answerable::<RetrieveAttribute<'static>>();
        answerable::<RetrieveAttributeValue<'static>>();
        answerable::<AppendAttributes<'static>>();
        answerable::<AppendAttributes<'static, Complete>>();
        answerable::<UpdateAttributes<'static>>();
        answerable::<UpdateAttributes<'static, Complete>>();
        answerable::<PartialAttributeUpdate<'static>>();
        answerable::<ReplaceAttribute<'static>>();
        answerable::<SetAttributeValue<'static>>();
        answerable::<DeleteAttribute<'static>>();
        answerable::<BatchCreate<'static>>();
        answerable::<BatchUpsert<'static>>();
        answerable::<BatchUpdate<'static>>();
        answerable::<BatchMerge<'static>>();
        answerable::<BatchDelete<'static>>();
    }

    /// Compiles only when the temporal operations are answerable, in each representation and completeness, with the
    /// pages a query links.
    #[test]
    fn every_temporal_operation_is_answerable() {
        answerable::<CreateOrUpdateTemporalEvolution<'static>>();
        answerable::<CreateOrUpdateSimplifiedTemporalEvolution<'static>>();
        answerable::<AddTemporalAttributes<'static>>();
        answerable::<DeleteTemporalAttribute<'static>>();
        answerable::<ModifyAttributeInstance<'static>>();
        answerable::<DeleteAttributeInstance<'static>>();
        answerable::<DeleteTemporalEvolution<'static>>();
        answerable::<RetrieveTemporalEvolution<'static, NormalizedTemporal>>();
        answerable::<RetrieveTemporalEvolution<'static, SimplifiedTemporal>>();
        answerable::<RetrieveTemporalEvolution<'static, Aggregated>>();
        answerable::<RetrieveTemporalEvolution<'static, NormalizedTemporal, Projected>>();
        answerable::<RetrieveTemporalEvolution<'static, SimplifiedTemporal, Projected>>();
        answerable::<RetrieveTemporalEvolution<'static, Aggregated, Projected>>();
        answerable::<QueryTemporalEvolution<'static, NormalizedTemporal>>();
        answerable::<QueryTemporalEvolution<'static, SimplifiedTemporal>>();
        answerable::<QueryTemporalEvolution<'static, Aggregated>>();
        answerable::<QueryTemporalEvolution<'static, NormalizedTemporal, Projected>>();
        answerable::<QueryTemporalEvolution<'static, SimplifiedTemporal, Projected>>();
        answerable::<QueryTemporalEvolution<'static, Aggregated, Projected>>();
        answerable::<IntervalRequest<'static, TemporalEntity<Output>>>();
        answerable::<IntervalRequest<'static, TemporalEntity<Output, Projected>>>();
        answerable::<IntervalRequest<'static, SimplifiedTemporalEntity>>();
        answerable::<IntervalRequest<'static, SimplifiedTemporalEntity<Projected>>>();
        answerable::<IntervalRequest<'static, AggregatedTemporalEntity>>();
        answerable::<IntervalRequest<'static, AggregatedTemporalEntity<Projected>>>();
        answerable::<PageRequest<'static, TemporalEntity<Output>>>();
        answerable::<PageRequest<'static, TemporalEntity<Output, Projected>>>();
        answerable::<PageRequest<'static, SimplifiedTemporalEntity>>();
        answerable::<PageRequest<'static, SimplifiedTemporalEntity<Projected>>>();
        answerable::<PageRequest<'static, AggregatedTemporalEntity>>();
        answerable::<PageRequest<'static, AggregatedTemporalEntity<Projected>>>();
    }

    /// Compiles only when the subscription and registration operations are answerable, for both kinds of subscription.
    #[test]
    fn every_subscription_and_registration_operation_is_answerable() {
        answerable::<CreateSubscription<'static, EntitySubscription>>();
        answerable::<CreateSubscription<'static, RegistrationSubscription>>();
        answerable::<RetrieveSubscription<'static, EntitySubscription>>();
        answerable::<RetrieveSubscription<'static, RegistrationSubscription>>();
        answerable::<QuerySubscriptions<EntitySubscription>>();
        answerable::<QuerySubscriptions<RegistrationSubscription>>();
        answerable::<UpdateSubscription<'static, EntitySubscription>>();
        answerable::<UpdateSubscription<'static, RegistrationSubscription>>();
        answerable::<DeleteSubscription<'static, EntitySubscription>>();
        answerable::<DeleteSubscription<'static, RegistrationSubscription>>();
        answerable::<RegisterContextSource<'static>>();
        answerable::<RetrieveRegistration<'static>>();
        answerable::<QueryRegistrations<'static>>();
        answerable::<UpdateRegistration<'static>>();
        answerable::<DeleteRegistration<'static>>();
    }

    /// Compiles only when the discovery, stored context, entity map and snapshot operations are answerable.
    #[test]
    fn every_discovery_context_map_and_snapshot_operation_is_answerable() {
        answerable::<RetrieveEntityTypes>();
        answerable::<RetrieveEntityTypeDetails>();
        answerable::<RetrieveEntityTypeInfo<'static>>();
        answerable::<RetrieveAttributes>();
        answerable::<RetrieveAttributeDetails>();
        answerable::<RetrieveAttributeInfo<'static>>();
        answerable::<RetrieveSourceIdentity>();
        answerable::<AddContext<'static>>();
        answerable::<ListContexts>();
        answerable::<ListContextDetails>();
        answerable::<ServeContext<'static>>();
        answerable::<ServeContextDetails<'static>>();
        answerable::<ServeContextWithCore<'static>>();
        answerable::<DeleteContext<'static>>();
        answerable::<CreateEntityMap<'static>>();
        answerable::<CreateTemporalEntityMap<'static>>();
        answerable::<RetrieveEntityMap<'static>>();
        answerable::<UpdateEntityMap<'static>>();
        answerable::<DeleteEntityMap<'static>>();
        answerable::<CreateSnapshot<'static>>();
        answerable::<CloneSnapshot<'static>>();
        answerable::<RetrieveSnapshot<'static>>();
        answerable::<UpdateSnapshot<'static>>();
        answerable::<DeleteSnapshot<'static>>();
        answerable::<PurgeSnapshots<'static>>();
    }

    /// Compiles only when `Head`, `WithLocality` and `OnSnapshot` of an answerable operation are answerable.
    #[test]
    fn every_wrapper_of_an_answerable_operation_is_answerable() {
        answerable::<Head<'static, RetrieveEntity<'static, Lossless>>>();
        answerable::<WithLocality<'static, DeleteEntity<'static>>>();
        answerable::<OnSnapshot<'static, QueryEntities<'static, Lossless>>>();
    }
}
