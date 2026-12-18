use crate::{
    documents::{returned_entity_map, returned_registration, returned_subscription, user_context},
    fixtures::{context_id, entity_map_id, registration_id, snapshot_id, speed, subscription_id},
};
use iri_rs::IriRefBuf;
use ngsi_ld::{
    http::operation::{
        ListContextDetails,
        ListContexts,
        RetrieveAttributeDetails,
        RetrieveAttributeInfo,
        RetrieveAttributes,
        RetrieveEntityMap,
        RetrieveEntityTypeDetails,
        RetrieveEntityTypeInfo,
        RetrieveEntityTypes,
        RetrieveRegistration,
        RetrieveSnapshot,
        RetrieveSourceIdentity,
        RetrieveSubscription,
        ServeContext,
        ServeContextDetails,
        ServeContextWithCore,
        UpdateSnapshot,
    },
    model::{
        ConformanceVersion,
        Context,
        ContextEntry,
        ContextMetadata,
        ContextSourceIdentity,
        EntityTypeName,
        InlineContext,
        Output,
        discovery::{AttributeDetails, AttributeInfo, AttributeList, EntityTypeDetails, EntityTypeInfo, EntityTypeList},
    },
    snapshot::{Snapshot, SnapshotFragment},
    subscription::{EntitySubscription, RegistrationSubscription},
};
use url::Url;

/// The snapshot of the fast vehicles, as a broker returns it, with its status and the `@context` it names.
fn returned_snapshot() -> Snapshot<Output> {
    Snapshot::parse(concat!(
        r#"{"id":"urn:ngsi-ld:Snapshot:1","type":"Snapshot","snapshotQueries":[{"type":"Query","entities":[{"type":"Vehicle"}],"q":"speed>50"}],"#,
        r#""snapshotLifetime":"PT1H","snapshotStatus":"success","snapshotQueriesDetails":[{"resultStatus":"success"}],"#,
        r#""createdAt":"2024-05-01T10:00:00Z","expiresAt":"2030-01-01T00:00:00Z","@context":"https://example.org/context.jsonld"}"#
    ))
    .unwrap()
}

/// A `@context` defining `speed` and naming another context.
fn stored_context() -> Context {
    Context::Multiple(vec![
        ContextEntry::Inline(r#"{"speed":"https://example.org/speed"}"#.parse::<InlineContext>().unwrap()),
        ContextEntry::Reference(IriRefBuf::new("https://example.org/context.jsonld".to_owned()).unwrap()),
    ])
}

/// The metadata of the stored `@context` cached from `url`.
fn cached(url: &str) -> ContextMetadata {
    ContextMetadata::parse(&format!(
        r#"{{"URL":"{url}","localId":"urn:ngsi-ld:context:c1","kind":"Cached","createdAt":"2024-05-01T10:00:00Z","numberOfHits":3,"extraInfo":{{"etag":"x1"}}}}"#
    ))
    .unwrap()
}

/// The entity type `Vehicle`.
fn vehicle_type() -> EntityTypeName {
    "Vehicle".parse().unwrap()
}

// Clauses 6.10.3.2 and 6.12.3.2: 200 with the subscription.
reads_back! {
    outcomes: [returned_subscription()];
    retrieve_subscription_reads_back_the_subscription {
        let id = subscription_id();
        RetrieveSubscription::builder().id(&id).kind(EntitySubscription).build()
    }
    retrieve_registration_subscription_reads_back_the_subscription {
        let id = subscription_id();
        RetrieveSubscription::builder().id(&id).kind(RegistrationSubscription).build()
    }
}

// Clause 6.9.3.1: 200 with the registration.
reads_back! {
    outcomes: [returned_registration()];
    retrieve_registration_reads_back_the_registration {
        let id = registration_id();
        RetrieveRegistration::builder().id(&id).build()
    }
}

// Clauses 6.32.3.1 and 6.33.3.1: 200 with the snapshot, which its update answers with too.
reads_back! {
    outcomes: [returned_snapshot()];
    retrieve_snapshot_reads_back_the_snapshot {
        let id = snapshot_id();
        RetrieveSnapshot::builder().id(&id).build()
    }
    update_snapshot_reads_back_the_snapshot_updated {
        let id = snapshot_id();
        let fragment = SnapshotFragment::builder().lifetime("PT2H".parse().unwrap()).build().unwrap();
        UpdateSnapshot::builder().id(&id).fragment(&fragment).build()
    }
}

// Clause 6.36.3.1: 200 with the entity map.
reads_back! {
    outcomes: [returned_entity_map()];
    retrieve_entity_map_reads_back_the_entity_map {
        let id = entity_map_id();
        RetrieveEntityMap::builder().id(&id).build()
    }
}

// Clause 6.37.3.1: 200 with the identity of the context source.
reads_back! {
    outcomes: [ContextSourceIdentity::parse(concat!(
        r#"{"id":"urn:ngsi-ld:ContextSource:cs1","type":"ContextSourceIdentity","contextSourceAlias":"broker-1","#,
        r#""contextSourceUptime":"P1DT2H","contextSourceTimeAt":"2024-05-01T10:00:00Z","#,
        r#""contextSourceExtras":{"version":"1.2","tenants":["t1"]}}"#
    )).unwrap()];
    retrieve_source_identity_reads_back_the_identity {
        RetrieveSourceIdentity
    }
}

// Clauses 6.25.3.1 to 6.28.3.1: 200 with the discovery document.
reads_back! {
    outcomes: [EntityTypeList::parse(r#"{"id":"urn:ngsi-ld:EntityTypeList:1","type":"EntityTypeList","typeList":["Vehicle","https://example.org/OffStreetParking"]}"#).unwrap()];
    retrieve_entity_types_reads_back_the_list_of_types {
        RetrieveEntityTypes::builder().build()
    }
}

reads_back! {
    outcomes: [EntityTypeInfo::parse(concat!(
        r#"{"id":"https://example.org/Vehicle","type":"EntityTypeInfo","attributeDetails":["#,
        r#"{"id":"https://example.org/speed","type":"Attribute","attributeName":"speed","attributeTypes":["Property"]}],"#,
        r#""entityCount":2,"typeName":"Vehicle"}"#
    )).unwrap()];
    retrieve_entity_type_info_reads_back_the_information_of_the_type {
        let entity_type = vehicle_type();
        RetrieveEntityTypeInfo::builder().entity_type(&entity_type).build()
    }
}

reads_back! {
    outcomes: [AttributeList::parse(r#"{"id":"urn:ngsi-ld:AttributeList:1","type":"AttributeList","attributeList":["speed","https://example.org/brandName"]}"#).unwrap()];
    retrieve_attributes_reads_back_the_list_of_attributes {
        RetrieveAttributes::builder().build()
    }
}

reads_back! {
    outcomes: [AttributeInfo::parse(concat!(
        r#"{"id":"https://example.org/speed","type":"Attribute","attributeName":"speed","attributeCount":3,"#,
        r#""attributeTypes":["Property","GeoProperty"],"typeNames":["Vehicle","Bus"]}"#
    )).unwrap()];
    retrieve_attribute_info_reads_back_the_information_of_the_attribute {
        let attribute = speed();
        RetrieveAttributeInfo::builder().attribute(&attribute).build()
    }
}

// Clauses 6.30.3.1 and ETSI TS 104 175 clause 13.4.4: 200 with the `@context` stored.
reads_back! {
    outcomes: [stored_context(), user_context()];
    serve_context_reads_back_the_context {
        let id = context_id();
        ServeContext::builder().id(&id).build()
    }
    serve_context_with_core_reads_back_the_context {
        let id = context_id();
        ServeContextWithCore::builder().id(&id).core(ConformanceVersion::new(1, 9)).build()
    }
}

reads_back! {
    outcomes: [cached("https://example.org/context.jsonld")];
    serve_context_details_reads_back_the_metadata_of_the_context {
        let id = context_id();
        ServeContextDetails::builder().id(&id).build()
    }
}

// Tables 6.25.3.1-2 and 6.27.3.1-2: 200 with the details of every type or attribute.
reads_back! {
    outcomes: [vec![
        EntityTypeDetails::parse(r#"{"id":"https://example.org/Vehicle","type":"EntityType","attributeNames":["speed","isParked"],"typeName":"Vehicle"}"#).unwrap(),
        EntityTypeDetails::parse(r#"{"id":"https://example.org/Bus","type":"EntityType","attributeNames":["speed"],"typeName":"Bus"}"#).unwrap(),
    ]];
    retrieve_entity_type_details_reads_back_the_details_of_every_type {
        RetrieveEntityTypeDetails::builder().build()
    }
}

reads_back! {
    outcomes: [vec![
        AttributeDetails::parse(r#"{"id":"https://example.org/speed","type":"Attribute","attributeName":"speed","typeNames":["Vehicle"]}"#).unwrap(),
        AttributeDetails::parse(r#"{"id":"https://example.org/brandName","type":"Attribute","attributeName":"brandName","typeNames":["Vehicle","Bus"]}"#).unwrap(),
    ]];
    retrieve_attribute_details_reads_back_the_details_of_every_attribute {
        RetrieveAttributeDetails::builder().build()
    }
}

// Table 6.29.3.2-2: 200 with the URL of every stored `@context`, or with the metadata of each.
reads_back! {
    outcomes: [vec![
        Url::parse("https://example.org/context.jsonld").unwrap(),
        Url::parse("http://broker.test/ngsi-ld/v1/jsonldContexts/urn:ngsi-ld:context:c1").unwrap(),
    ]];
    list_contexts_reads_back_the_url_of_every_context {
        ListContexts::builder().build()
    }
}

reads_back! {
    outcomes: [vec![cached("https://example.org/context.jsonld"), cached("https://example.org/other.jsonld")]];
    list_context_details_reads_back_the_metadata_of_every_context {
        ListContextDetails::builder().build()
    }
}
