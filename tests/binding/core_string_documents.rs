//! Core strings written as JSON-LD value objects in the other documents a broker answers as compacted JSON-LD: a
//! subscription, a registration, a snapshot, an entity map and the identity of a context source are each returned as
//! "A JSON-LD object representing" it (clauses 5.8.3, 5.10.1, 5.14.1, 5.15.1 and 5.16.3), compacted against the
//! `@context` of the request (clause 5.5.7). A context source notification is sent with a context (clause 6.3.9), and a snapshot
//! notification is a JSON-LD object whose `id` and `type` are its `@id` and `@type` (clauses 5.16.6 and 5.3.4).
//!
//! Each member whose Core term has no type mapping and that holds a string reads in every spelling of JSON-LD 1.1 API
//! section 6.3.2 as the bare string does, and is written back bare. A fragment deletes each member whose Core term has
//! no type mapping with the NGSI-LD Null in either spelling (clause 4.5.0).

use crate::core_strings::{NULL, reads_as_bare};
use ngsi_ld::{
    model::{ContextSourceIdentity, Output},
    query::temporal_query::TemporalQuery,
    registration::{CSourceNotification, CSourceRegistration, EntityMap, Problem, RegistrationFragment, RegistrationMember},
    snapshot::{EntityQuery, QueryDocument, Snapshot, SnapshotFragment, SnapshotMember, SnapshotNotification, TemporalEvolutionQuery},
    subscription::{EntitySubscription, ReadErrorKind, RegistrationSubscription, Subscription, SubscriptionFragment, SubscriptionMember},
};

/// The `entities` of a subscription on vehicles.
const VEHICLES: &str = r#""entities":[{"type":"Vehicle"}]"#;

/// The `endpoint` of a subscription.
const ENDPOINT: &str = r#""endpoint":{"uri":"http://my.endpoint.org/notify"}"#;

/// A subscription with `members` before `notification`, which holds `notification`.
fn subscription(members: &str, notification: &str) -> String {
    format!(r#"{{"id":"urn:ngsi-ld:Subscription:s1","type":"Subscription",{members},"notification":{{{notification}}}}}"#)
}

/// Asserts that each spelling of `text` in place of `%` in the subscription reads and is written as the bare string.
fn subscription_reads_as_bare(members: &str, notification: &str, text: &str) {
    reads_as_bare(&subscription(members, notification), text, Subscription::<Output>::parse, |read| {
        read.render().to_string()
    });
}

#[test]
fn each_core_string_of_a_subscription_reads_as_the_bare_string() {
    for (member, text) in [
        (r#""subscriptionName":%"#, r#""Speed watch""#),
        (r#""description":%"#, r#""Vehicles over the limit""#),
        (r#""notificationTrigger":[%]"#, r#""entityCreated""#),
        (r#""q":%"#, r#""speed>50""#),
        (r#""scopeQ":%"#, r#""/Madrid""#),
        (r#""csf":%"#, r#""brandName==\"Mercedes\"""#),
        (r#""lang":%"#, r#""fr-CH,fr;q=0.9""#),
        (r#""expandValues":%"#, r#""gender""#),
        (r#""jsonKeys":%"#, r#""parkingTickets""#),
        (r#""jsonldContext":%"#, r#""https://example.org/context.jsonld""#),
        (r#""ngsildConformance":%"#, r#""1.8""#),
        (r#""status":%"#, r#""active""#),
        (r#""geoQ":{"georel":%,"geometry":"Point","coordinates":[8,40]}"#, r#""near;maxDistance==2000""#),
        (r#""geoQ":{"georel":"near;maxDistance==2000","geometry":%,"coordinates":[8,40]}"#, r#""Point""#),
        (
            r#""geoQ":{"georel":"near;maxDistance==2000","geometry":"Point","coordinates":[8,40],"geoproperty":%}"#,
            r#""location""#,
        ),
    ] {
        subscription_reads_as_bare(&format!("{VEHICLES},{member}"), ENDPOINT, text);
    }
    subscription_reads_as_bare(r#""entities":[{"type":"Vehicle","idPattern":%}]"#, ENDPOINT, r#""urn:ngsi-ld:Vehicle:.*""#);
}

#[test]
fn each_core_string_of_the_notification_parameters_of_a_subscription_reads_as_the_bare_string() {
    for (notification, text) in [
        (format!(r#""format":%,{ENDPOINT}"#), r#""keyValues""#),
        (format!(r#""pick":[%],{ENDPOINT}"#), r#""speed""#),
        (format!(r#""omit":[%],{ENDPOINT}"#), r#""speed""#),
        (format!(r#""join":%,{ENDPOINT}"#), r#""inline""#),
        (r#""endpoint":{"uri":%}"#.to_owned(), r#""http://my.endpoint.org/notify""#),
        (
            r#""endpoint":{"uri":"http://my.endpoint.org/notify","accept":%}"#.to_owned(),
            r#""application/ld+json""#,
        ),
        (
            r#""endpoint":{"uri":"http://my.endpoint.org/notify","receiverInfo":[{"key":%,"value":"body=json"}]}"#.to_owned(),
            r#""Prefer""#,
        ),
        (
            r#""endpoint":{"uri":"http://my.endpoint.org/notify","receiverInfo":[{"key":"Prefer","value":%}]}"#.to_owned(),
            r#""body=json""#,
        ),
        (
            r#""endpoint":{"uri":"mqtt://broker.example.org/notify","notifierInfo":[{"key":"MQTT-Version","value":%}]}"#.to_owned(),
            r#""mqtt5.0""#,
        ),
        (format!(r#"{ENDPOINT},"status":%"#), r#""ok""#),
    ] {
        subscription_reads_as_bare(VEHICLES, &notification, text);
    }
}

#[test]
fn a_subscription_fragment_deletes_each_core_string_with_the_null_in_either_spelling() {
    for (member, written) in [
        (SubscriptionMember::SubscriptionName, r#"{"subscriptionName":%}"#),
        (SubscriptionMember::Description, r#"{"description":%}"#),
        (SubscriptionMember::Entities, r#"{"entities":[%]}"#),
        (SubscriptionMember::NotificationTrigger, r#"{"notificationTrigger":[%]}"#),
        (SubscriptionMember::TimeInterval, r#"{"timeInterval":%}"#),
        (SubscriptionMember::Throttling, r#"{"throttling":%}"#),
        (SubscriptionMember::Q, r#"{"q":%}"#),
        (SubscriptionMember::GeoQ, r#"{"geoQ":%}"#),
        (SubscriptionMember::ScopeQ, r#"{"scopeQ":%}"#),
        (SubscriptionMember::Csf, r#"{"csf":%}"#),
        (SubscriptionMember::Lang, r#"{"lang":%}"#),
        (SubscriptionMember::ExpandValues, r#"{"expandValues":%}"#),
        (SubscriptionMember::JsonKeys, r#"{"jsonKeys":%}"#),
        (SubscriptionMember::LocalOnly, r#"{"localOnly":%}"#),
        (SubscriptionMember::SplitEntities, r#"{"splitEntities":%}"#),
        (SubscriptionMember::IsActive, r#"{"isActive":%}"#),
        (SubscriptionMember::JsonldContext, r#"{"jsonldContext":%}"#),
        (SubscriptionMember::NgsildConformance, r#"{"ngsildConformance":%}"#),
    ] {
        let fragment = reads_as_bare(written, NULL, SubscriptionFragment::<EntitySubscription>::parse, |read| {
            read.render().to_string()
        });
        assert!(fragment.deletes(member), "{written}");
    }
    let fragment = reads_as_bare(r#"{"temporalQ":%}"#, NULL, SubscriptionFragment::<RegistrationSubscription>::parse, |read| {
        read.render().to_string()
    });
    assert!(fragment.deletes(SubscriptionMember::TemporalQ));
}

/// `watchedAttributes` maps to `@vocab`, `tenant` and `datasetId` to `@id` and `expiresAt` to `DateTime`, so
/// compaction writes the Null of clause 4.5.0 there bare, and a value object is a literal of another meaning.
#[test]
fn a_fragment_refuses_the_value_object_null_of_a_member_whose_term_has_a_type_mapping() {
    let null = r#"{"@value":"urn:ngsi-ld:null"}"#;
    for written in [r#"{"watchedAttributes":[%]}"#, r#"{"datasetId":[%]}"#, r#"{"expiresAt":%}"#] {
        let text = written.replace('%', null);
        assert!(SubscriptionFragment::<EntitySubscription>::parse(&text).is_err(), "{text}");
    }
    for written in [r#"{"tenant":%}"#, r#"{"datasetId":[%]}"#, r#"{"expiresAt":%}"#] {
        let text = written.replace('%', null);
        assert!(RegistrationFragment::parse(&text).is_err(), "{text}");
    }
}

/// A registration with `members` after its mandatory ones.
fn registration(members: &str) -> String {
    format!(
        r#"{{"id":"urn:ngsi-ld:ContextSourceRegistration:r1","type":"ContextSourceRegistration","information":[{{"entities":[{{"type":"Vehicle"}}]}}],"endpoint":"http://my.csource.org:1026/",{members}}}"#
    )
}

/// Asserts that each spelling of `text` in place of `%` in `document` reads and is written as the bare string.
fn registration_reads_as_bare(document: &str, text: &str) {
    reads_as_bare(document, text, CSourceRegistration::<Output>::parse, |read| read.render().to_string());
}

/// A geometry written as a string (clause 4.7.2).
const POINT: &str = r#""{\"type\":\"Point\",\"coordinates\":[8,40]}""#;

#[test]
fn each_core_string_of_a_registration_reads_as_the_bare_string() {
    for (member, text) in [
        (r#""registrationName":%"#, r#""Vehicles""#),
        (r#""description":%"#, r#""Vehicle source""#),
        (r#""contextSourceInfo":[{"key":%,"value":"application/ld+json"}]"#, r#""accept""#),
        (r#""contextSourceInfo":[{"key":"accept","value":%}]"#, r#""application/ld+json""#),
        (r#""contextSourceAlias":%"#, r#""csource-1""#),
        (r#""mode":%"#, r#""inclusive""#),
        (r#""operations":[%]"#, r#""retrieveEntity""#),
        (r#""management":{"cacheDuration":%}"#, r#""PT10S""#),
        (r#""scope":%"#, r#""/Madrid""#),
        (r#""location":%"#, POINT),
        (r#""observationSpace":%"#, POINT),
        (r#""operationSpace":%"#, POINT),
        (r#""refreshRate":%"#, r#""PT1M""#),
        (r#""status":%"#, r#""ok""#),
    ] {
        registration_reads_as_bare(&registration(member), text);
    }
    registration_reads_as_bare(
        r#"{"id":"urn:ngsi-ld:ContextSourceRegistration:r1","type":"ContextSourceRegistration","information":[{"entities":[{"type":"Vehicle"}]}],"endpoint":%}"#,
        r#""http://my.csource.org:1026/""#,
    );
    registration_reads_as_bare(
        r#"{"id":"urn:ngsi-ld:ContextSourceRegistration:r1","type":"ContextSourceRegistration","information":[{"entities":[{"type":"Vehicle","idPattern":%}]}],"endpoint":"http://my.csource.org:1026/"}"#,
        r#""urn:ngsi-ld:Vehicle:.*""#,
    );
}

#[test]
fn a_registration_fragment_deletes_each_core_string_with_the_null_in_either_spelling() {
    for (member, written) in [
        (RegistrationMember::RegistrationName, r#"{"registrationName":%}"#),
        (RegistrationMember::Description, r#"{"description":%}"#),
        (RegistrationMember::ContextSourceInfo, r#"{"contextSourceInfo":[%]}"#),
        (RegistrationMember::ContextSourceAlias, r#"{"contextSourceAlias":%}"#),
        (RegistrationMember::Mode, r#"{"mode":%}"#),
        (RegistrationMember::Operations, r#"{"operations":[%]}"#),
        (RegistrationMember::Management, r#"{"management":%}"#),
        (RegistrationMember::Scope, r#"{"scope":%}"#),
        (RegistrationMember::Location, r#"{"location":%}"#),
        (RegistrationMember::ObservationSpace, r#"{"observationSpace":%}"#),
        (RegistrationMember::OperationSpace, r#"{"operationSpace":%}"#),
        (RegistrationMember::ObservationInterval, r#"{"observationInterval":%}"#),
        (RegistrationMember::ManagementInterval, r#"{"managementInterval":%}"#),
        (RegistrationMember::RefreshRate, r#"{"refreshRate":%}"#),
    ] {
        let fragment = reads_as_bare(written, NULL, RegistrationFragment::parse, |read| read.render().to_string());
        assert!(fragment.deletes(member), "{written}");
    }
}

/// Clause 4.5.0 gives a mandatory member no Null, in either spelling.
#[test]
fn a_registration_fragment_refuses_the_null_of_its_endpoint_and_information_in_either_spelling() {
    for null in [NULL, r#"{"@value":"urn:ngsi-ld:null","@language":"fr"}"#] {
        for text in [format!(r#"{{"endpoint":{null}}}"#), format!(r#"{{"information":[{null}]}}"#)] {
            let error = RegistrationFragment::parse(&text).unwrap_err();
            assert!(
                matches!(&error.kind, ReadErrorKind::Invalid { source } if matches!(source.problems(), [Problem::MandatoryMemberDeleted { .. }])),
                "{text}: {error:?}"
            );
        }
    }
}

#[test]
fn the_trigger_reason_of_a_context_source_notification_reads_as_the_bare_string() {
    let notification = format!(
        r#"{{"id":"urn:ngsi-ld:Notification:2","type":"ContextSourceNotification","subscriptionId":"urn:ngsi-ld:Subscription:registrations","notifiedAt":"2024-05-01T10:00:00Z","triggerReason":%,"data":[{}]}}"#,
        registration(r#""mode":"inclusive""#)
    );
    reads_as_bare(&notification, r#""newlyMatching""#, CSourceNotification::parse, |read| {
        read.render().to_string()
    });
}

/// A snapshot holding `members` after its status.
fn snapshot(members: &str) -> String {
    format!(r#"{{"id":"urn:ngsi-ld:Snapshot:1","type":"Snapshot","snapshotStatus":"success","expiresAt":"2030-01-01T00:00:00Z",{members}}}"#)
}

#[test]
fn each_core_string_of_a_snapshot_and_its_notification_reads_as_the_bare_string() {
    for (members, text) in [
        (r#""snapshotLifetime":%"#, r#""PT1H""#),
        (r#""endpoint":%"#, r#""http://my.endpoint.org/notify""#),
        (r#""receiverInfo":[{"key":%,"value":"body=json"}]"#, r#""Prefer""#),
        (r#""snapshotQueries":[{"type":"Query","entities":[{"type":"Vehicle"}],"q":%}]"#, r#""speed>50""#),
        (r#""snapshotQueriesDetails":[{"resultStatus":%}]"#, r#""success""#),
    ] {
        reads_as_bare(&snapshot(members), text, Snapshot::<Output>::parse, |read| read.render().to_string());
    }
    reads_as_bare(
        r#"{"id":"urn:ngsi-ld:Snapshot:1","type":"Snapshot","snapshotStatus":%,"expiresAt":"2030-01-01T00:00:00Z"}"#,
        r#""preparing""#,
        Snapshot::<Output>::parse,
        |read| read.render().to_string(),
    );
    for (snapshot_id, status) in [("%", r#""success""#), (r#""urn:ngsi-ld:Snapshot:1""#, "%")] {
        let notification = format!(
            r#"{{"id":"urn:ngsi-ld:Notification:1","type":"SnapshotNotification","expiresAt":"2030-01-01T00:00:00Z","notifiedAt":"2024-05-01T10:05:00Z","snapshotId":{snapshot_id},"snapshotPriority":5,"snapshotStatus":{status}}}"#
        );
        let text = if snapshot_id == "%" { r#""urn:ngsi-ld:Snapshot:1""# } else { r#""success""# };
        reads_as_bare(&notification, text, SnapshotNotification::parse, |read| read.render().to_string());
    }
}

#[test]
fn a_snapshot_fragment_deletes_each_core_string_with_the_null_in_either_spelling() {
    for (member, written) in [
        (SnapshotMember::SnapshotLifetime, r#"{"snapshotLifetime":%}"#),
        (SnapshotMember::SnapshotPriority, r#"{"snapshotPriority":%}"#),
        (SnapshotMember::Endpoint, r#"{"endpoint":%}"#),
        (SnapshotMember::ReceiverInfo, r#"{"receiverInfo":[%]}"#),
    ] {
        let fragment = reads_as_bare(written, NULL, SnapshotFragment::parse, |read| read.render().to_string());
        assert!(fragment.deletes(member), "{written}");
    }
}

#[test]
fn each_core_string_of_a_query_reads_as_the_bare_string() {
    for (member, text) in [
        (r#""q":%"#, r#""speed>50""#),
        (r#""scopeQ":%"#, r#""/Madrid""#),
        (r#""attrs":[%]"#, r#""speed""#),
        (r#""pick":[%]"#, r#""speed""#),
        (r#""omit":[%]"#, r#""scope""#),
        (r#""csf":%"#, r#""brandName==\"Mercedes\"""#),
        (r#""containedBy":[%]"#, r#""urn:ngsi-ld:Building:1""#),
        (r#""expandValues":%"#, r#""gender""#),
        (r#""entityMapLifetime":%"#, r#""PT1H""#),
        (r#""jsonKeys":%"#, r#""parkingTickets""#),
        (r#""join":%"#, r#""inline""#),
        (r#""lang":%"#, r#""fr-CH,fr;q=0.9""#),
        (r#""ordering":{"orderBy":[%]}"#, r#""name""#),
        (r#""ordering":{"orderBy":["name"],"collation":%}"#, r#""und-u-ks-identic""#),
        (
            r#""ordering":{"orderBy":["location;dist-asc"],"geometry":%,"coordinates":[[13.3986,52.5547],[13.4,52.6]]}"#,
            r#""LineString""#,
        ),
    ] {
        let query = format!(r#"{{"type":"Query","entities":[{{"type":"Vehicle"}}],{member}}}"#);
        reads_as_bare(&query, text, QueryDocument::<EntityQuery>::parse, |read| read.render().to_string());
    }
}

#[test]
fn each_core_string_of_a_temporal_query_reads_as_the_bare_string() {
    for (members, text) in [
        (r#""temporalQ":{"timerel":%,"timeAt":"2030-01-01T00:00:00Z"}"#, r#""before""#),
        (
            r#""temporalQ":{"timerel":"before","timeAt":"2030-01-01T00:00:00Z","timeproperty":%}"#,
            r#""modifiedAt""#,
        ),
        (
            r#""temporalQ":{"timerel":"before","timeAt":"2030-01-01T00:00:00Z"},"aggrParams":{"aggrMethods":%,"aggrPeriodDuration":"PT1H"}"#,
            r#""min,max""#,
        ),
        (
            r#""temporalQ":{"timerel":"before","timeAt":"2030-01-01T00:00:00Z"},"aggrParams":{"aggrMethods":"min,max","aggrPeriodDuration":%}"#,
            r#""PT1H""#,
        ),
    ] {
        let query = format!(r#"{{"type":"Query","entities":[{{"type":"Vehicle"}}],{members}}}"#);
        reads_as_bare(&query, text, QueryDocument::<TemporalEvolutionQuery>::parse, |read| read.render().to_string());
    }
    for (members, text) in [
        (r#""aggrMethods":%,"aggrPeriodDuration":"PT1H""#, r#""min,max""#),
        (r#""aggrMethods":"min,max","aggrPeriodDuration":%"#, r#""PT1H""#),
    ] {
        let query = format!(r#"{{"timerel":"before","timeAt":"2030-01-01T00:00:00Z",{members}}}"#);
        reads_as_bare(&query, text, TemporalQuery::parse, |read| read.render().to_string());
    }
}

#[test]
fn each_core_string_of_an_entity_map_and_of_a_context_source_identity_reads_as_the_bare_string() {
    for (members, text) in [
        (r#""entityMap":{"urn:ngsi-ld:Vehicle:A4567":[%]},"linkedMaps":{}"#, r#""@none""#),
        (
            r#""entityMap":{"urn:ngsi-ld:Vehicle:A4567":[%]},"linkedMaps":{}"#,
            r#""urn:ngsi-ld:ContextSourceRegistration:r1""#,
        ),
        (
            r#""entityMap":{},"linkedMaps":{"urn:ngsi-ld:ContextSourceRegistration:r1":%}"#,
            r#""urn:ngsi-ld:EntityMap:remote7""#,
        ),
    ] {
        let map = format!(r#"{{"id":"urn:ngsi-ld:EntityMap:1","type":"EntityMap","expiresAt":"2030-01-01T00:00:00Z",{members}}}"#);
        reads_as_bare(&map, text, EntityMap::parse, |read| read.render().to_string());
    }
    for (members, text) in [
        (r#""contextSourceAlias":%,"contextSourceUptime":"P1DT2H""#, r#""broker-1""#),
        (r#""contextSourceAlias":"broker-1","contextSourceUptime":%"#, r#""P1DT2H""#),
    ] {
        let identity =
            format!(r#"{{"id":"urn:ngsi-ld:ContextSource:cs1","type":"ContextSourceIdentity",{members},"contextSourceTimeAt":"2024-05-01T10:00:00Z"}}"#);
        reads_as_bare(&identity, text, ContextSourceIdentity::parse, |read| read.render().to_string());
    }
}
