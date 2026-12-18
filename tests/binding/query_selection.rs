//! How Query Entities and Retrieve Entity name their entities and their representation (clauses 4.17, 5.2.33,
//! 6.3.7, 6.4.3.2 and 6.23.3.1), and how an inline join reads linked entities a projection narrowed (clauses 4.21
//! and 4.5.23.2).

use crate::{
    fixtures::{context, endpoint, json, response, vehicle_id},
    query_projected,
    query_vehicles,
    retrieve_entity,
};
use iri_rs::iri;
use ngsi_ld::{
    http::{
        RequestError,
        operation::{ArgumentError, GeoJson, InlineJoin, Operation, QueryMethod, RepresentationSpelling, Simplified, SystemAttributes},
    },
    model::{Attribute, AttributeName, Entity, EntityId, Instances, Lossless, OneOrMany, Output, Projected, Representation},
    query::{
        EntitySelector,
        IdPattern,
        Join,
        Locality,
        SelectorType,
        builders::SelectorTypeBuilder,
        projection::{EntityMember, Projection},
    },
};
use pretty_assertions::assert_eq;

/// Two vehicle ids.
fn vehicles() -> [EntityId; 2] {
    [
        EntityId::from(iri!("urn:ngsi-ld:Vehicle:A4567")),
        EntityId::from(iri!("urn:ngsi-ld:Vehicle:B9211")),
    ]
}

/// The linked entity of the relationship `name` of `entity`.
fn linked<'a>(entity: &'a Entity<Output>, name: &str) -> &'a Entity<Output, Projected> {
    let name: AttributeName = name.parse().unwrap();
    let Some(Attribute::Relationship(relationship)) = entity.attribute(&name).map(Instances::first) else {
        panic!("`{name}` is not a Relationship");
    };
    relationship.output().entity.as_ref().and_then(OneOrMany::as_one).unwrap()
}

#[test]
fn several_selectors_are_sent_in_the_query_body_of_a_post_query() {
    let vehicle: SelectorType = "Vehicle".parse().unwrap();
    let [a4567, _] = vehicles();
    let ids = [a4567];
    let pattern: IdPattern = "^urn:ngsi-ld:Car:A.*$|^urn:ngsi-ld:Car:B.*$".parse().unwrap();
    let selectors = [EntitySelector::new("Car".parse().unwrap()).with_id_pattern(pattern), EntitySelector::all()];
    let mut query = query_vehicles(Some(&vehicle), None, Lossless::Normalized);
    query.ids = &ids;
    query.selectors = &selectors;
    query.method = QueryMethod::Post;
    let request = query.to_request(&endpoint()).unwrap();
    assert_eq!(request.uri().path(), "/ngsi-ld/v1/entityOperations/query");
    assert_eq!(request.uri().query(), None);
    assert_eq!(
        json(request.body()),
        json(
            br#"{"type":"Query","entities":[
                {"type":"Vehicle","id":"urn:ngsi-ld:Vehicle:A4567"},
                {"type":"Car","idPattern":"^urn:ngsi-ld:Car:A.*$|^urn:ngsi-ld:Car:B.*$"},
                {"type":"*"}
            ]}"#
        )
    );
}

#[test]
fn selectors_alone_bound_a_post_query_and_without_a_type_parameter_need_no_type() {
    let selectors = [
        EntitySelector::new("Vehicle".parse().unwrap()).with_ids(OneOrMany::try_from(vehicles().to_vec()).unwrap()),
        EntitySelector::new("Car".parse().unwrap()),
    ];
    let mut query = query_vehicles(None, None, Simplified);
    query.selectors = &selectors;
    query.method = QueryMethod::Post;
    let request = query.to_request(&endpoint()).unwrap();
    assert_eq!(request.uri().query(), Some("format=simplified"));
    assert_eq!(
        json(request.body()),
        json(br#"{"type":"Query","entities":[{"type":"Vehicle","id":["urn:ngsi-ld:Vehicle:A4567","urn:ngsi-ld:Vehicle:B9211"]},{"type":"Car"}]}"#)
    );
    let ids = vehicles();
    let mut untyped = query;
    untyped.ids = &ids;
    assert!(matches!(
        untyped.to_request(&endpoint()),
        Err(RequestError::Argument(ArgumentError::SelectorWithoutType))
    ));
}

#[test]
fn a_get_query_carries_a_selector_given_alone_as_its_parameters() {
    let pattern: IdPattern = "^urn:ngsi-ld:Vehicle:.*$".parse().unwrap();
    let selectors = [EntitySelector::new("Vehicle".parse().unwrap())
        .with_ids(OneOrMany::try_from(vehicles().to_vec()).unwrap())
        .with_id_pattern(pattern)];
    let mut query = query_vehicles(None, None, Lossless::Normalized);
    query.selectors = &selectors;
    assert_eq!(
        query.to_request(&endpoint()).unwrap().uri().query(),
        Some("type=Vehicle&id=urn%3Angsi-ld%3AVehicle%3AA4567,urn%3Angsi-ld%3AVehicle%3AB9211&idPattern=%5Eurn%3Angsi-ld%3AVehicle%3A.%2A%24")
    );
}

#[test]
fn a_get_query_refuses_more_than_one_selection() {
    let vehicle: SelectorType = "Vehicle".parse().unwrap();
    let car = [EntitySelector::new("Car".parse().unwrap())];
    let mut beside_type = query_vehicles(Some(&vehicle), None, Lossless::Normalized);
    beside_type.selectors = &car;
    assert!(matches!(
        beside_type.to_request(&endpoint()),
        Err(RequestError::Argument(ArgumentError::SeveralSelectorsInQueryString))
    ));
    let two = [EntitySelector::new("Car".parse().unwrap()), EntitySelector::new("Bus".parse().unwrap())];
    let mut two_selectors = query_vehicles(None, None, Lossless::Normalized);
    two_selectors.selectors = &two;
    assert!(matches!(
        two_selectors.to_request(&endpoint()),
        Err(RequestError::Argument(ArgumentError::SeveralSelectorsInQueryString))
    ));
    let mut posted = two_selectors;
    posted.method = QueryMethod::Post;
    assert!(posted.to_request(&endpoint()).is_ok());
}

#[test]
fn every_type_is_sent_as_a_star_and_makes_the_query_local() {
    let every = SelectorType::All;
    let query = query_vehicles(Some(&every), None, Lossless::Normalized);
    assert_eq!(query.to_request(&endpoint()).unwrap().uri().query(), Some("type=*"));
    let mut posted = query.clone();
    posted.method = QueryMethod::Post;
    assert_eq!(
        json(posted.to_request(&endpoint()).unwrap().body()),
        json(br#"{"type":"Query","entities":[{"type":"*"}]}"#)
    );
    let mut distributed = query;
    distributed.locality = Locality::Distributed;
    assert!(matches!(
        distributed.to_request(&endpoint()),
        Err(RequestError::Argument(ArgumentError::AllTypesNotLocal))
    ));
    let every_selector = [EntitySelector::all()];
    let mut distributed_selector = query_vehicles(None, None, Lossless::Normalized);
    distributed_selector.selectors = &every_selector;
    distributed_selector.method = QueryMethod::Post;
    distributed_selector.locality = Locality::Distributed;
    assert!(matches!(
        distributed_selector.to_request(&endpoint()),
        Err(RequestError::Argument(ArgumentError::AllTypesNotLocal))
    ));
}

#[test]
fn an_id_pattern_with_a_top_level_alternation_is_sent_whole() {
    let vehicle: SelectorType = "Vehicle".parse().unwrap();
    let pattern: IdPattern = "^a$|^b$".parse().unwrap();
    let mut query = query_vehicles(Some(&vehicle), None, Lossless::Normalized);
    query.id_pattern = Some(&pattern);
    assert_eq!(
        query.to_request(&endpoint()).unwrap().uri().query(),
        Some("type=Vehicle&idPattern=%5Ea%24%7C%5Eb%24")
    );
    let mut posted = query;
    posted.method = QueryMethod::Post;
    assert_eq!(
        json(posted.to_request(&endpoint()).unwrap().body()),
        json(br#"{"type":"Query","entities":[{"type":"Vehicle","idPattern":"^a$|^b$"}]}"#)
    );
}

#[test]
fn every_representation_spelling_of_table_6_3_7_1_is_sent() {
    let vehicle: SelectorType = "Vehicle".parse().unwrap();
    let spelled = |spelling: RepresentationSpelling| {
        let mut query = query_vehicles(Some(&vehicle), None, Simplified);
        query.spelling = spelling;
        query.system_attributes = SystemAttributes::Include;
        query.to_request(&endpoint()).unwrap().uri().query().map(str::to_owned)
    };
    let base = RepresentationSpelling::default();
    assert_eq!(spelled(base).as_deref(), Some("type=Vehicle&format=simplified&options=sysAttrs"));
    assert_eq!(spelled(base.key_values()).as_deref(), Some("type=Vehicle&format=keyValues&options=sysAttrs"));
    assert_eq!(
        spelled(base.in_options().key_values()).as_deref(),
        Some("type=Vehicle&options=keyValues,sysAttrs")
    );
    let id = vehicle_id();
    let mut normalized = retrieve_entity(&id, Lossless::Normalized);
    normalized.spelling = base.explicit_normalized();
    assert_eq!(normalized.to_request(&endpoint()).unwrap().uri().query(), Some("format=normalized"));
    let mut concise = retrieve_entity(&id, Lossless::Concise);
    concise.spelling = base.in_options();
    assert_eq!(concise.to_request(&endpoint()).unwrap().uri().query(), Some("options=concise"));
    let site: AttributeName = "site".parse().unwrap();
    let mut geo_json = retrieve_entity(
        &id,
        GeoJson {
            form: Simplified,
            geometry_property: Some(&site),
        },
    );
    geo_json.spelling = base.in_options().key_values();
    assert_eq!(
        geo_json.to_request(&endpoint()).unwrap().uri().query(),
        Some("geometryProperty=site&options=keyValues")
    );
}

/// The vehicle of clause 4.5.23.2 (Annex C.2.2) as a broker answers `pick=id,type,isParked{name}` with an inline
/// join: the projection applies to the linked entity too, which keeps only `name`.
const NARROWED_INLINE: &str = r#"[{
    "id": "urn:ngsi-ld:Vehicle:A4567",
    "type": "Vehicle",
    "isParked": {
        "type": "Relationship",
        "objectType": "OffStreetParking",
        "object": "urn:ngsi-ld:OffStreetParking:Downtown1",
        "entity": {
            "name": {"value": "Top Parking", "type": "Property"}
        },
        "observedAt": "2017-07-29T12:00:04Z"
    }
}]"#;

#[test]
fn an_inline_join_reads_linked_entities_a_nested_projection_narrowed() {
    let vehicle: SelectorType = "Vehicle".parse().unwrap();
    let pick: Projection = "id,type,isParked{name}".parse().unwrap();
    let mut query = query_vehicles(Some(&vehicle), None, Lossless::Normalized);
    query.pick = Some(&pick);
    query.join = Some(Join::Inline);
    assert_eq!(
        query.to_request(&endpoint()).unwrap().uri().query(),
        Some("type=Vehicle&pick=id,type,isParked%7Bname%7D&join=inline")
    );
    let page = query.decode(&context(), response(200, &[], NARROWED_INLINE)).unwrap();
    let parking = linked(&page.items()[0], "isParked");
    assert_eq!(parking.id, None);
    assert_eq!(parking.entity_type, None);
    assert_eq!(parking.attributes.len(), 1);
}

#[test]
fn a_projected_inline_join_reads_linked_entities_keeping_only_their_id() {
    let vehicle: SelectorType = "Vehicle".parse().unwrap();
    let pick: Projection = "isParked{name,id},id".parse().unwrap();
    let mut query = query_projected(Some(&vehicle), None, Lossless::Concise);
    query.pick = Some(&pick);
    query.join = Some(Join::Inline);
    assert_eq!(
        query.to_request(&endpoint()).unwrap().uri().query(),
        Some("type=Vehicle&pick=isParked%7Bname,id%7D,id&join=inline&format=concise")
    );
    let body = r#"[{"id":"urn:ngsi-ld:Vehicle:A4567","isParked":{"object":"urn:ngsi-ld:OffStreetParking:Downtown1","entity":{"id":"urn:ngsi-ld:OffStreetParking:Downtown1","name":"Top Parking"}}}]"#;
    let page = query.decode(&context(), response(200, &[], body)).unwrap();
    let entity = &page.items()[0];
    assert_eq!(entity.entity_type, None);
    let name: AttributeName = "isParked".parse().unwrap();
    let Some(Attribute::Relationship(relationship)) = entity.attribute(&name).map(Instances::first) else {
        panic!("not a Relationship");
    };
    let parking = relationship.output().entity.as_ref().and_then(OneOrMany::as_one).unwrap();
    assert_eq!(parking.id.as_ref().map(EntityId::as_str), Some("urn:ngsi-ld:OffStreetParking:Downtown1"));
    assert_eq!(parking.entity_type, None);
    assert_eq!(
        json(entity.render(Representation::Concise).to_string().as_bytes()),
        json(br#"{"id":"urn:ngsi-ld:Vehicle:A4567","isParked":{"object":"urn:ngsi-ld:OffStreetParking:Downtown1","entity":{"id":"urn:ngsi-ld:OffStreetParking:Downtown1","name":"Top Parking"}}}"#)
    );
}

#[test]
fn an_inline_retrieve_reads_linked_entities_of_a_list_relationship_without_id_and_type() {
    let id = vehicle_id();
    let pick: Projection = "id,type,route{name}".parse().unwrap();
    let mut retrieve = retrieve_entity(&id, Lossless::Normalized);
    retrieve.pick = Some(&pick);
    retrieve.join = Some(InlineJoin::Inline);
    let body = r#"{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle","route":{"type":"ListRelationship","objectType":"City","objectList":[{"object":"urn:ngsi-ld:City:Antwerp"},{"object":"urn:ngsi-ld:City:Rotterdam"}],"entityList":[{"name":{"type":"Property","value":"Antwerp"}},{"name":{"type":"Property","value":"Rotterdam"}}]}}"#;
    let entity = retrieve.decode(&context(), response(200, &[], body)).unwrap().into_body();
    let route: AttributeName = "route".parse().unwrap();
    let Some(Attribute::ListRelationship(relationship)) = entity.attribute(&route).map(Instances::first) else {
        panic!("not a ListRelationship");
    };
    let cities = relationship.output().entity_list.as_ref().unwrap();
    assert_eq!(cities.len(), 2);
    assert!(cities.iter().all(|city| city.id.is_none() && city.entity_type.is_none()));
    assert_eq!(json(entity.render(Representation::Normalized).to_string().as_bytes()), json(body.as_bytes()));
}

#[test]
fn a_flattened_join_for_complete_entities_refuses_a_nested_projection_removing_id_or_type() {
    let vehicle: SelectorType = "Vehicle".parse().unwrap();
    let narrowing: Projection = "id,type,isParked{name}".parse().unwrap();
    let mut flat = query_vehicles(Some(&vehicle), None, Lossless::Normalized);
    flat.pick = Some(&narrowing);
    flat.join = Some(Join::Flat);
    assert!(matches!(
        flat.to_request(&endpoint()),
        Err(RequestError::Argument(ArgumentError::ProjectionRemovesMember { member: EntityMember::Id }))
    ));
    let keeping: Projection = "id,type,isParked{id,type,name}".parse().unwrap();
    let mut kept = flat.clone();
    kept.pick = Some(&keeping);
    assert!(kept.to_request(&endpoint()).is_ok());
    let omitting: Projection = "isParked{type}".parse().unwrap();
    let mut omitted = flat.clone();
    omitted.pick = None;
    omitted.omit = Some(&omitting);
    assert!(matches!(
        omitted.to_request(&endpoint()),
        Err(RequestError::Argument(ArgumentError::ProjectionRemovesMember { member: EntityMember::Type }))
    ));
    let mut projected = query_projected(Some(&vehicle), None, Lossless::Normalized);
    projected.pick = Some(&narrowing);
    projected.join = Some(Join::Flat);
    assert!(projected.to_request(&endpoint()).is_ok());
}

#[test]
fn a_type_selection_cannot_hold_every_type_beside_another() {
    for text in ["*|Vehicle", "(*;A)", "Vehicle,*"] {
        assert!(text.parse::<SelectorType>().is_err(), "{text}");
    }
    assert!(SelectorTypeBuilder::from("*").build().is_err());
    let alone = [EntitySelector::all()];
    let mut query = query_vehicles(None, None, Lossless::Normalized);
    query.selectors = &alone;
    assert_eq!(query.to_request(&endpoint()).unwrap().uri().query(), Some("type=*"));
}
