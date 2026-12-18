use crate::{
    answering::answered,
    context_sources::vehicle_source,
    fixtures::{
        context_id,
        endpoint,
        entity_map_id,
        location,
        query,
        refused,
        registration_id,
        snapshot_id,
        speed,
        subscription_id,
        vehicle,
        vehicle_id,
        vehicles,
    },
};
use bytes::Bytes;
use headers::{ETag, HeaderMapExt};
use http::{Response, StatusCode, Version};
use iri_rs::iri;
use ngsi_ld::{
    http::{
        BatchCreateOutcome,
        BatchOutcome,
        CreateOutcome,
        NotUpdatedDetails,
        ResourceCreated,
        ResponseContext,
        TemporalUpsertOutcome,
        UpdateOutcome,
        UpdateResult,
        UpsertOutcome,
        headers::NgsiLdResultsCount,
        operation::{
            AddContext,
            AddTemporalAttributes,
            AppendAttributes,
            BatchCreate,
            BatchDelete,
            BatchMerge,
            BatchUpdate,
            BatchUpsert,
            CloneSnapshot,
            CreateEntity,
            CreateOrUpdateSimplifiedTemporalEvolution,
            CreateOrUpdateTemporalEvolution,
            CreateSnapshot,
            CreateSubscription,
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
            Head,
            MergeEntity,
            MergeSimplifiedEntity,
            ModifyAttributeInstance,
            Operation,
            PartialAttributeUpdate,
            PurgeEntities,
            PurgeSnapshots,
            RegisterContextSource,
            ReplaceAttribute,
            ReplaceEntity,
            RetrieveEntity,
            SetAttributeValue,
            UpdateAttributes,
            UpdateEntityMap,
            UpdateRegistration,
            UpdateSubscription,
        },
    },
    model::{
        Attribute,
        AttributeFragment,
        Change,
        Complete,
        Context,
        ContextEntry,
        DateTime,
        EntityFragment,
        InlineContext,
        Input,
        InstanceId,
        Lossless,
        Property,
        SimplifiedFragment,
        Value,
        evolution::{SimplifiedTemporalInput, TemporalAttributes, TemporalEntity, TemporalValue, TemporalValues},
    },
    query::EntitySelector,
    registration::RegistrationFragment,
    scripted::Answer,
    snapshot::{QueryDocument, Snapshot, SnapshotClone, SnapshotId},
    subscription::{Activation, Endpoint, EntitySubscription, NotificationParams, RegistrationSubscription, Subscription, SubscriptionFragment},
};
use pretty_assertions::assert_eq;

/// A fragment that stops the vehicle, naming no entity.
fn stopped() -> EntityFragment {
    EntityFragment::builder().property("speed", 0).build().unwrap()
}

/// A fragment that stops the vehicle, naming it.
fn stopped_vehicle() -> EntityFragment<Complete> {
    EntityFragment::for_entity(iri!("urn:ngsi-ld:Vehicle:A4567"), "Vehicle")
        .property("speed", 0)
        .build()
        .unwrap()
}

/// The `speed` of the vehicle, as a client sends it.
fn speed_attribute() -> Attribute<Input> {
    Property::builder(90).build().unwrap().into()
}

/// One instance of the speed, as temporal attributes a client adds.
fn speed_instances() -> TemporalAttributes<Input> {
    let mut attributes = TemporalAttributes::<Input>::new();
    attributes.insert(speed(), speed_attribute()).unwrap();
    attributes
}

/// The time the speed of the vehicle was observed at.
fn observed() -> DateTime {
    "2018-08-01T12:03:00Z".parse().unwrap()
}

/// A temporal evolution of the speed of the vehicle, as a client sends it.
fn evolution() -> TemporalEntity<Input> {
    TemporalEntity::builder()
        .id(iri!("urn:ngsi-ld:Vehicle:A4567"))
        .entity_type("Vehicle")
        .property("speed", Property::builder(120).observed_at(observed()))
        .build()
        .unwrap()
}

/// The same evolution in simplified temporal representation.
fn simplified_evolution() -> SimplifiedTemporalInput {
    let speed = TemporalValues::Property(vec![TemporalValue {
        value: Value::from(120),
        time: observed(),
    }]);
    SimplifiedTemporalInput::builder()
        .id(iri!("urn:ngsi-ld:Vehicle:A4567"))
        .entity_type("Vehicle")
        .values("speed", speed)
        .build()
        .unwrap()
}

/// The endpoint that receives the notifications of a subscription.
fn notification() -> NotificationParams<Input> {
    NotificationParams::builder(Endpoint::builder("http://my.endpoint.org/notify").build().unwrap())
        .build()
        .unwrap()
}

/// The selector of every vehicle.
fn every_vehicle() -> EntitySelector {
    EntitySelector::new("Vehicle".parse().unwrap())
}

/// A subscription to every vehicle.
fn entity_subscription() -> Subscription<Input> {
    Subscription::builder()
        .entities([every_vehicle()])
        .notification(notification())
        .build()
        .unwrap()
}

/// A subscription to the registrations of every vehicle.
fn registration_subscription() -> Subscription<Input, RegistrationSubscription> {
    Subscription::registration_builder()
        .entities([every_vehicle()])
        .notification(notification())
        .build()
        .unwrap()
}

/// A snapshot of the fast vehicles.
fn snapshot() -> Snapshot<Input> {
    let fast = QueryDocument::builder()
        .entities([every_vehicle()])
        .q("speed>50".parse().unwrap())
        .build()
        .unwrap();
    Snapshot::builder().query(fast).build().unwrap()
}

/// A `@context` defining `speed`.
fn speed_context() -> Context {
    Context::Single(ContextEntry::Inline(
        r#"{"speed":"https://example.org/speed"}"#.parse::<InlineContext>().unwrap(),
    ))
}

/// The id of an instance of the speed.
fn instance_id() -> InstanceId {
    "urn:ngsi-ld:attribute:instance:1".parse().unwrap()
}

/// A time in the future.
fn later() -> DateTime {
    "2030-01-01T00:00:00Z".parse().unwrap()
}

/// The result of an attribute operation that changed `speed` and not `brandName`.
fn partly_updated() -> UpdateResult {
    UpdateResult {
        updated: vec![speed()],
        not_updated: vec![NotUpdatedDetails {
            attribute_name: "brandName".parse().unwrap(),
            reason: "the context source is unavailable".to_owned(),
            registration_id: Some("urn:ngsi-ld:ContextSourceRegistration:r1".parse().unwrap()),
        }],
    }
}

// Clause 6.4.3.1: 201 with the `Location` of the entity, or 207 with it and the result of the distributed part.
reads_back! {
    outcomes: [
        CreateOutcome::Created { location: location("/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567") },
        CreateOutcome::PartiallyCreated { location: location("/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567"), result: refused() },
    ];
    create_entity_reads_back_a_creation_and_a_partial_creation {
        let entity = vehicle();
        CreateEntity::builder().entity(&entity).build()
    }
}

// Clauses 6.10.3.1, 6.12.3.1, 6.29.3.1 and 6.31.3.1: 201 with the `Location` of the resource the broker named.
reads_back! {
    outcomes: [ResourceCreated::new(location("/ngsi-ld/v1/resources/urn:ngsi-ld:Resource:1"))];
    create_subscription_reads_back_the_location_of_the_subscription {
        let subscription = entity_subscription();
        CreateSubscription::builder().subscription(&subscription).build()
    }
    create_registration_subscription_reads_back_the_location_of_the_subscription {
        let subscription = registration_subscription();
        CreateSubscription::builder().subscription(&subscription).build()
    }
    register_context_source_reads_back_the_location_of_the_registration {
        let registration = vehicle_source();
        RegisterContextSource::builder().registration(&registration).build()
    }
    create_snapshot_reads_back_the_location_of_the_snapshot {
        let snapshot = snapshot();
        CreateSnapshot::builder().snapshot(&snapshot).build()
    }
    clone_snapshot_reads_back_the_location_of_the_clone {
        let id = snapshot_id();
        let clone = SnapshotClone::builder()
            .id("urn:ngsi-ld:Snapshot:2".parse::<SnapshotId>().unwrap())
            .lifetime("P1D".parse().unwrap())
            .build()
            .unwrap();
        CloneSnapshot::builder().id(&id).clone(&clone).build()
    }
    add_context_reads_back_the_location_of_the_stored_context {
        let context = speed_context();
        AddContext::builder().context(&context).build()
    }
}

// Clause 6.18.3.1: 201 with the `Location` of the evolution created, or 204 for one updated.
reads_back! {
    outcomes: [
        TemporalUpsertOutcome::Created { location: location("/ngsi-ld/v1/temporal/entities/urn:ngsi-ld:Vehicle:A4567") },
        TemporalUpsertOutcome::Updated,
    ];
    create_or_update_temporal_evolution_reads_back_a_creation_and_an_update {
        let entity = evolution();
        CreateOrUpdateTemporalEvolution::builder().entity(&entity).build()
    }
    create_or_update_simplified_temporal_evolution_reads_back_a_creation_and_an_update {
        let entity = simplified_evolution();
        CreateOrUpdateSimplifiedTemporalEvolution::builder().entity(&entity).build()
    }
}

// Clauses 6.4.3.3, 6.5.3.2 to 6.5.3.4, 6.7.3.4, 6.16.3.1, 6.17.3.1 and 6.31.3.1: 204, or 207 with the result entity by
// entity.
reads_back! {
    outcomes: [BatchOutcome::Done, BatchOutcome::Partial(refused())];
    delete_entity_reads_back_done_and_a_partial_result {
        let id = vehicle_id();
        DeleteEntity::builder().id(&id).build()
    }
    replace_entity_reads_back_done_and_a_partial_result {
        let entity = vehicle();
        ReplaceEntity::builder().entity(&entity).build()
    }
    merge_entity_reads_back_done_and_a_partial_result {
        let (id, fragment) = (vehicle_id(), stopped());
        MergeEntity::builder().id(&id).fragment(&fragment).build()
    }
    merge_entity_with_a_named_fragment_reads_back_done_and_a_partial_result {
        let (id, fragment) = (vehicle_id(), stopped_vehicle());
        MergeEntity::builder().id(&id).fragment(&fragment).build()
    }
    merge_simplified_entity_reads_back_done_and_a_partial_result {
        let id = vehicle_id();
        let fragment = SimplifiedFragment::builder().value("speed", 0).build().unwrap();
        MergeSimplifiedEntity::builder().id(&id).fragment(&fragment).build()
    }
    purge_entities_reads_back_done_and_a_partial_result {
        let vehicles = vehicles();
        PurgeEntities::builder().entity_type(&vehicles).build()
    }
    batch_update_reads_back_done_and_a_partial_result {
        let fragments = [stopped_vehicle()];
        BatchUpdate::builder().fragments(&fragments).build()
    }
    batch_delete_reads_back_done_and_a_partial_result {
        let ids = [vehicle_id()];
        BatchDelete::builder().ids(&ids).build()
    }
    batch_merge_reads_back_done_and_a_partial_result {
        let fragments = [stopped_vehicle()];
        BatchMerge::builder().fragments(&fragments).build()
    }
    set_attribute_value_reads_back_done_and_a_partial_result {
        let (id, name, value) = (vehicle_id(), speed(), Value::from(30));
        SetAttributeValue::builder().id(&id).name(&name).value(&value).build()
    }
    purge_snapshots_reads_back_done_and_a_partial_result {
        let expired = query("snapshotStatus==\"expired\"");
        PurgeSnapshots::builder().q(&expired).build()
    }
}

// Clause 6.14.3.1: 201 with the ids of the entities created, or 207 with the result entity by entity.
reads_back! {
    outcomes: [BatchCreateOutcome::Created(vec![vehicle_id()]), BatchCreateOutcome::Partial(refused())];
    batch_create_reads_back_the_created_ids_and_a_partial_result {
        let entities = [vehicle()];
        BatchCreate::builder().entities(&entities).build()
    }
}

// Clause 6.15.3.1: 201 with the ids of the entities created, 204 when every entity was updated, or 207.
reads_back! {
    outcomes: [UpsertOutcome::Created(vec![vehicle_id()]), UpsertOutcome::Updated, UpsertOutcome::Partial(refused())];
    batch_upsert_reads_back_the_created_ids_an_update_and_a_partial_result {
        let entities = [vehicle()];
        BatchUpsert::builder().entities(&entities).build()
    }
}

// Clauses 6.6.3 and 6.7.3: 204 when every attribute was changed, or 207 with those changed and those not.
reads_back! {
    outcomes: [UpdateOutcome::Done, UpdateOutcome::Partial(partly_updated())];
    update_attributes_reads_back_done_and_a_partial_update {
        let (id, fragment) = (vehicle_id(), stopped());
        UpdateAttributes::builder().id(&id).fragment(&fragment).build()
    }
    update_attributes_with_a_named_fragment_reads_back_done_and_a_partial_update {
        let (id, fragment) = (vehicle_id(), stopped_vehicle());
        UpdateAttributes::builder().id(&id).fragment(&fragment).build()
    }
    append_attributes_reads_back_done_and_a_partial_update {
        let (id, fragment) = (vehicle_id(), stopped());
        AppendAttributes::builder().id(&id).fragment(&fragment).build()
    }
    append_attributes_with_a_named_fragment_reads_back_done_and_a_partial_update {
        let (id, fragment) = (vehicle_id(), stopped_vehicle());
        AppendAttributes::builder().id(&id).fragment(&fragment).build()
    }
    partial_attribute_update_reads_back_done_and_a_partial_update {
        let (id, name) = (vehicle_id(), speed());
        let change = Change::Set(AttributeFragment::from(Attribute::from(Property::builder(0).build().unwrap()).into_patch()));
        PartialAttributeUpdate::builder().id(&id).name(&name).attribute(&change).build()
    }
    replace_attribute_reads_back_done_and_a_partial_update {
        let (id, name, attribute) = (vehicle_id(), speed(), speed_attribute());
        ReplaceAttribute::builder().id(&id).name(&name).attribute(&attribute).build()
    }
    delete_attribute_reads_back_done_and_a_partial_update {
        let (id, name) = (vehicle_id(), speed());
        DeleteAttribute::builder().id(&id).name(&name).build()
    }
}

// A success without a body: 204 No Content.
reads_back! {
    outcomes: [()];
    delete_snapshot_reads_back_no_content {
        let id = snapshot_id();
        DeleteSnapshot::builder().id(&id).build()
    }
    delete_temporal_evolution_reads_back_no_content {
        let id = vehicle_id();
        DeleteTemporalEvolution::builder().id(&id).build()
    }
    delete_registration_reads_back_no_content {
        let id = registration_id();
        DeleteRegistration::builder().id(&id).build()
    }
    delete_entity_map_reads_back_no_content {
        let id = entity_map_id();
        DeleteEntityMap::builder().id(&id).build()
    }
    delete_attribute_instance_reads_back_no_content {
        let (id, name, instance_id) = (vehicle_id(), speed(), instance_id());
        DeleteAttributeInstance::builder().id(&id).name(&name).instance_id(&instance_id).build()
    }
    add_temporal_attributes_reads_back_no_content {
        let (id, attributes) = (vehicle_id(), speed_instances());
        AddTemporalAttributes::builder().id(&id).attributes(&attributes).build()
    }
    modify_attribute_instance_reads_back_no_content {
        let (id, name, instance_id, instance) = (vehicle_id(), speed(), instance_id(), speed_attribute());
        ModifyAttributeInstance::builder().id(&id).name(&name).instance_id(&instance_id).instance(&instance).build()
    }
    delete_temporal_attribute_reads_back_no_content {
        let (id, name) = (vehicle_id(), speed());
        DeleteTemporalAttribute::builder().id(&id).name(&name).build()
    }
    update_registration_reads_back_no_content {
        let id = registration_id();
        let fragment = RegistrationFragment::builder().expires_at(later()).build().unwrap();
        UpdateRegistration::builder().id(&id).fragment(&fragment).build()
    }
    update_subscription_reads_back_no_content {
        let id = subscription_id();
        let fragment = SubscriptionFragment::builder().activation(Activation::Paused).build().unwrap();
        UpdateSubscription::builder().id(&id).fragment(&fragment).build()
    }
    update_registration_subscription_reads_back_no_content {
        let id = subscription_id();
        let fragment = SubscriptionFragment::registration_builder().activation(Activation::Paused).build().unwrap();
        UpdateSubscription::builder().id(&id).fragment(&fragment).build()
    }
    delete_subscription_reads_back_no_content {
        let id = subscription_id();
        DeleteSubscription::builder().id(&id).kind(EntitySubscription).build()
    }
    delete_registration_subscription_reads_back_no_content {
        let id = subscription_id();
        DeleteSubscription::builder().id(&id).kind(RegistrationSubscription).build()
    }
    delete_context_reads_back_no_content {
        let id = context_id();
        DeleteContext::builder().id(&id).build()
    }
    update_entity_map_reads_back_no_content {
        let (id, expires_at) = (entity_map_id(), later());
        UpdateEntityMap::builder().id(&id).expires_at(&expires_at).build()
    }
}

#[test]
fn head_of_retrieve_entity_reads_back_the_version_and_headers_of_the_head() {
    let id = vehicle_id();
    let retrieve = RetrieveEntity::builder().id(&id).format(Lossless::Normalized).build();
    let head = Head::new(&retrieve);
    let mut received = Response::new(Bytes::new());
    *received.status_mut() = StatusCode::NO_CONTENT;
    *received.version_mut() = Version::HTTP_2;
    received.headers_mut().typed_insert("\"v1\"".parse::<ETag>().unwrap());
    received.headers_mut().typed_insert(NgsiLdResultsCount::new(1));
    // The response is read into the head, and the comparison keeps the headers it carried.
    let headers = received.headers().clone();
    let request = head.to_request(&endpoint()).unwrap();
    let scripted = head.decode(&ResponseContext::new(&request), received).unwrap();
    let read = answered(&head, Answer::outcome(scripted)).unwrap();
    assert_eq!(read.version(), Version::HTTP_2);
    assert_eq!(read.headers(), &headers);
}
