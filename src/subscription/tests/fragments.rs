//! Subscription fragments.

use crate::{
    model::{ConformanceVersion, MemberChange, MemberProblem, Representation, SimplifiedSpelling},
    query::{EntitySplitting, Locality, geoquery::GeoQuery, language_filter::LanguageFilter, q::Query, scope_query::ScopeQuery, temporal_query},
    subscription::{
        Activation,
        Endpoint,
        EndpointMember,
        NotificationMember,
        NotificationParams,
        NotificationTrigger,
        Problem,
        SubscriptionField,
        SubscriptionFragment,
        SubscriptionMember,
        tests::{
            building::{full_notification, full_selectors},
            problems,
        },
    },
};
use pretty_assertions::assert_eq;
use strum::IntoEnumIterator;
use url::Url;

#[test]
fn a_fragment_sets_q_and_deletes_the_watched_attributes() {
    let fragment = SubscriptionFragment::builder()
        .q("speed>50".parse::<Query>().unwrap())
        .delete(SubscriptionMember::WatchedAttributes)
        .build()
        .unwrap();
    assert_eq!(
        fragment.render().to_string(),
        r#"{"type":"Subscription","watchedAttributes":["urn:ngsi-ld:null"],"q":"speed>50"}"#
    );
    assert!(fragment.deletes(SubscriptionMember::WatchedAttributes));
    assert!(!fragment.deletes(SubscriptionMember::Q));
}

/// Clause 4.5.0: where an array is required, the NGSI-LD Null is an array holding the single URI. Table 5.2.12-1
/// types `entities`, `watchedAttributes`, `notificationTrigger` and `datasetId` as arrays alone.
#[test]
fn a_fragment_deletes_an_array_member_with_the_array_null() {
    for member in [
        SubscriptionMember::Entities,
        SubscriptionMember::WatchedAttributes,
        SubscriptionMember::NotificationTrigger,
        SubscriptionMember::DatasetId,
    ] {
        let fragment = SubscriptionFragment::builder().delete(member).build().unwrap();
        let body = format!(r#"{{"type":"Subscription","{member}":["urn:ngsi-ld:null"]}}"#);
        assert_eq!(fragment.render().to_string(), body, "{member}");
    }
}

#[test]
fn a_fragment_deletes_a_member_typed_other_than_an_array_with_the_bare_null() {
    let fragment = SubscriptionFragment::builder()
        .delete(SubscriptionMember::Throttling)
        .delete(SubscriptionMember::Q)
        .build()
        .unwrap();
    insta::assert_snapshot!(
        fragment.render(),
        @r#"{"type":"Subscription","throttling":"urn:ngsi-ld:null","q":"urn:ngsi-ld:null"}"#
    );
}

#[test]
fn a_fragment_replaces_the_notification_whole() {
    let endpoint = Endpoint::builder("http://example.org/newNotificationEndPoint").build().unwrap();
    let fragment = SubscriptionFragment::builder()
        .notification(NotificationParams::builder(endpoint).build().unwrap())
        .build()
        .unwrap();
    assert_eq!(
        fragment.render().to_string(),
        r#"{"type":"Subscription","notification":{"endpoint":{"uri":"http://example.org/newNotificationEndPoint"}}}"#
    );
}

#[test]
fn a_fragment_replaces_the_notification_with_the_key_values_format() {
    let endpoint = Endpoint::builder("http://my.endpoint.org/notify").build().unwrap();
    let notification = NotificationParams::builder(endpoint)
        .format(Representation::Simplified)
        .simplified_spelling(SimplifiedSpelling::KeyValues)
        .build()
        .unwrap();
    let fragment = SubscriptionFragment::builder().notification(notification).build().unwrap();
    assert_eq!(
        fragment.render().to_string(),
        r#"{"type":"Subscription","notification":{"format":"keyValues","endpoint":{"uri":"http://my.endpoint.org/notify"}}}"#
    );
}

#[test]
fn a_fragment_pauses_until_a_date_and_deletes_members_in_canonical_order() {
    let pause = SubscriptionFragment::builder()
        .activation(Activation::Paused)
        .expires_at("2024-05-01T10:00:00Z".parse().unwrap())
        .build()
        .unwrap();
    assert_eq!(
        pause.render().to_string(),
        r#"{"type":"Subscription","isActive":false,"expiresAt":"2024-05-01T10:00:00Z"}"#
    );
    let deletions = SubscriptionFragment::builder()
        .delete(SubscriptionMember::Throttling)
        .delete(SubscriptionMember::Lang)
        .delete(SubscriptionMember::GeoQ)
        .delete(SubscriptionMember::ExpiresAt)
        .build()
        .unwrap();
    assert_eq!(
        deletions.render().to_string(),
        r#"{"type":"Subscription","throttling":"urn:ngsi-ld:null","geoQ":"urn:ngsi-ld:null","lang":"urn:ngsi-ld:null","expiresAt":"urn:ngsi-ld:null"}"#
    );
}

#[test]
fn a_fragment_refuses_members_a_subscription_cannot_hold_together() {
    let watching = SubscriptionFragment::builder().watched_attributes(["speed"]).time_interval(60).build();
    assert_eq!(problems(watching), [Problem::WatchedAttributesWithTimeInterval]);
    let throttled = SubscriptionFragment::builder().throttling(5).time_interval(60).build();
    assert_eq!(problems(throttled), [Problem::ThrottlingWithTimeInterval]);
    let both = SubscriptionFragment::builder()
        .q("speed>50".parse::<Query>().unwrap())
        .delete(SubscriptionMember::Q)
        .build();
    assert_eq!(
        problems(both),
        [Problem::Member(MemberProblem::SetAndDeleted {
            member: SubscriptionField::Subscription(SubscriptionMember::Q)
        })]
    );
    let no_name: [&str; 0] = [];
    assert_eq!(
        problems(SubscriptionFragment::builder().watched_attributes(no_name).build()),
        [Problem::Member(MemberProblem::Empty {
            member: SubscriptionField::Subscription(SubscriptionMember::WatchedAttributes)
        })]
    );
}

#[test]
fn a_fragment_with_every_member_of_an_entity_subscription_is_written_in_canonical_order() {
    let fragment = SubscriptionFragment::builder()
        .subscription_name("Speed watch")
        .description("Vehicles above 50")
        .entities(full_selectors())
        .watched_attributes(["speed"])
        .notification_triggers([NotificationTrigger::AttributeUpdated, NotificationTrigger::EntityCreated])
        .throttling(5)
        .q("speed>50".parse::<Query>().unwrap())
        .geo_q(GeoQuery::parse(r#"{"georel":"near;maxDistance==2000","geometry":"Point","coordinates":[8,40]}"#).unwrap())
        .scope_q("/Madrid/#".parse::<ScopeQuery>().unwrap())
        .csf("owner".parse::<Query>().unwrap())
        .dataset_ids(["@none".parse().unwrap(), "urn:ngsi-ld:dataset:gps".parse().unwrap()])
        .lang("fr-CH,fr;q=0.9".parse::<LanguageFilter>().unwrap())
        .expand_values(["gender", "colour"])
        .json_keys(["parkingTickets"])
        .locality(Locality::Distributed)
        .split_entities(EntitySplitting::Split)
        .notification(full_notification())
        .activation(Activation::Paused)
        .expires_at("2024-05-01T10:00:00Z".parse().unwrap())
        .jsonld_context("https://example.org/context.jsonld")
        .ngsild_conformance(ConformanceVersion::new(1, 8))
        .build()
        .unwrap();
    insta::assert_snapshot!(
        fragment.render(),
        @r#"{"type":"Subscription","subscriptionName":"Speed watch","description":"Vehicles above 50","entities":[{"type":"Vehicle","id":["urn:ngsi-ld:Vehicle:A4567","urn:ngsi-ld:Vehicle:B9211"]},{"type":"Vehicle","idPattern":"urn:ngsi-ld:Vehicle:.*"}],"watchedAttributes":["speed"],"notificationTrigger":["entityCreated","attributeUpdated"],"throttling":5,"q":"speed>50","geoQ":{"georel":"near;maxDistance==2000","geometry":"Point","coordinates":[8,40]},"scopeQ":"/Madrid/#","csf":"owner","datasetId":["@none","urn:ngsi-ld:dataset:gps"],"lang":"fr-CH,fr;q=0.9","expandValues":"gender,colour","jsonKeys":"parkingTickets","localOnly":false,"splitEntities":true,"notification":{"attributes":["speed"],"pick":["speed","brandName"],"omit":["owner"],"format":"concise","showChanges":true,"sysAttrs":false,"join":"inline","joinLevel":2,"endpoint":{"uri":"http://my.endpoint.org/notify","accept":"application/ld+json","timeout":2000,"cooldown":1000,"receiverInfo":[{"key":"Authorization","value":"Bearer abc"}],"notifierInfo":[{"key":"MQTT-Version","value":"mqtt5.0"}]}},"isActive":false,"expiresAt":"2024-05-01T10:00:00Z","jsonldContext":"https://example.org/context.jsonld","ngsildConformance":"1.8"}"#
    );
    assert_eq!(fragment.q(), Some(MemberChange::Set(&"speed>50".parse().unwrap())));
    assert_eq!(fragment.csf(), Some(MemberChange::Set(&"owner".parse().unwrap())));
    assert_eq!(fragment.activation(), Some(MemberChange::Set(Activation::Paused)));
}

#[test]
fn a_fragment_of_either_kind_writes_the_members_it_sets_and_deletes_in_canonical_order() {
    let entity = SubscriptionFragment::builder()
        .q("speed>50".parse::<Query>().unwrap())
        .csf("owner".parse::<Query>().unwrap())
        .delete(SubscriptionMember::WatchedAttributes)
        .delete(SubscriptionMember::Lang)
        .build()
        .unwrap();
    insta::assert_snapshot!(
        entity.render(),
        @r#"{"type":"Subscription","watchedAttributes":["urn:ngsi-ld:null"],"q":"speed>50","csf":"owner","lang":"urn:ngsi-ld:null"}"#
    );
    let temporal = temporal_query::between("2018-08-01T12:00:00Z".parse().unwrap(), "2018-08-01T13:00:00Z".parse().unwrap())
        .build()
        .unwrap();
    let registration = SubscriptionFragment::registration_builder()
        .temporal_q(temporal)
        .delete(SubscriptionMember::Throttling)
        .build()
        .unwrap();
    insta::assert_snapshot!(
        registration.render(),
        @r#"{"type":"Subscription","throttling":"urn:ngsi-ld:null","temporalQ":{"timerel":"between","timeAt":"2018-08-01T12:00:00Z","endTimeAt":"2018-08-01T13:00:00Z"}}"#
    );
}

#[test]
fn every_member_a_fragment_deletes_is_reported_as_deleted() {
    for member in SubscriptionMember::iter() {
        let entity = SubscriptionFragment::builder().delete(member).build();
        let registration = SubscriptionFragment::registration_builder().delete(member).build();
        if member == SubscriptionMember::TemporalQ {
            assert_eq!(problems(entity), [Problem::MemberOfOtherKind { member }]);
            assert!(registration.unwrap().deletes(member));
        } else {
            assert!(entity.unwrap().deletes(member), "{member}");
            assert!(registration.unwrap().deletes(member), "{member}");
        }
    }
}

#[test]
fn sf_01_a_fragment_reads_back_the_members_it_sets_and_deletes() {
    let query: Query = "speed>50".parse().unwrap();
    let fragment = SubscriptionFragment::builder()
        .q(query.clone())
        .delete(SubscriptionMember::Throttling)
        .build()
        .unwrap();
    assert_eq!(fragment.q(), Some(MemberChange::Set(&query)));
    assert_eq!(fragment.throttling(), Some(MemberChange::Delete));
    assert_eq!(fragment.description(), None);
    assert_eq!(fragment.csf(), None);
    assert_eq!(
        fragment.render().to_string(),
        r#"{"type":"Subscription","throttling":"urn:ngsi-ld:null","q":"speed>50"}"#
    );
}

#[test]
fn sf_02_each_kind_reads_back_its_own_member() {
    let csf: Query = "p==1".parse().unwrap();
    let entity = SubscriptionFragment::builder().csf(csf.clone()).build().unwrap();
    assert_eq!(entity.csf(), Some(MemberChange::Set(&csf)));
    assert_eq!(entity.render().to_string(), r#"{"type":"Subscription","csf":"p==1"}"#);
    let registration_csf = SubscriptionFragment::registration_builder().csf(csf.clone()).build().unwrap();
    assert_eq!(registration_csf.csf(), Some(MemberChange::Set(&csf)));
    let temporal = temporal_query::between("2018-08-01T12:00:00Z".parse().unwrap(), "2018-08-01T13:00:00Z".parse().unwrap())
        .build()
        .unwrap();
    let registration = SubscriptionFragment::registration_builder().temporal_q(temporal.clone()).build().unwrap();
    assert_eq!(registration.temporal_q(), Some(MemberChange::Set(&temporal)));
}

#[test]
fn sf_03_typed_members_read_back_as_given() {
    let fragment = SubscriptionFragment::builder()
        .subscription_name("vehicles")
        .watched_attributes(["speed"])
        .expand_values(["brand"])
        .activation(Activation::Paused)
        .jsonld_context("http://example.org/context.jsonld")
        .build()
        .unwrap();
    assert_eq!(fragment.subscription_name(), Some(MemberChange::Set("vehicles")));
    assert_eq!(
        fragment
            .watched_attributes()
            .map(|change| change.map(|names| names.iter().map(AsRef::as_ref).collect::<Vec<&str>>())),
        Some(MemberChange::Set(vec!["speed"]))
    );
    assert_eq!(fragment.expand_values().map(|change| change.map(<[_]>::len)), Some(MemberChange::Set(1)));
    assert_eq!(fragment.activation(), Some(MemberChange::Set(Activation::Paused)));
    assert_eq!(
        fragment.jsonld_context().map(|change| change.map(Url::as_str)),
        Some(MemberChange::Set("http://example.org/context.jsonld"))
    );
    assert!(!fragment.deletes(SubscriptionMember::IsActive));
}

#[test]
fn me_01_every_subscription_member_parses_back_from_its_name() {
    for member in SubscriptionMember::iter() {
        assert_eq!(member.to_string().parse::<SubscriptionMember>(), Ok(member));
    }
}

/// Asserts that every variant of each member enum is written and read back as itself.
macro_rules! members_round_trip {
    ($($member:ty),+ $(,)?) => {$(
        for member in <$member>::iter() {
            assert_eq!(member.to_string().parse::<$member>(), Ok(member));
        }
    )+};
}

#[test]
fn every_member_name_is_written_and_read_back() {
    members_round_trip!(SubscriptionMember, NotificationMember, EndpointMember);
    assert_eq!(SubscriptionField::from(EndpointMember::Uri).to_string(), "uri");
    assert_eq!(SubscriptionField::from(NotificationMember::JoinLevel).to_string(), "joinLevel");
    assert_eq!(SubscriptionField::from(SubscriptionMember::Q).to_string(), "q");
}
