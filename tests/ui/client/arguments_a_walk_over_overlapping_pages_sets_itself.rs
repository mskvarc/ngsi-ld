// A walk over overlapping pages orders the entities by `id`, limits the query to the broker's own data, which is all an
// ordering applies to (clause 4.23.1), and chooses each offset, so a query that sets one of them, or uses the entity map
// of a distributed one, has no such walk. Neither has one whose entities may lack their `id`.
use ngsi_ld::{
    client::{Client, Transport},
    http::operation::EntityMapRequest,
    query::{Locality, ordering, temporal_query::TemporalQuery},
};

fn walks<T: Transport>(client: &Client<T>, entity_map: &EntityMapRequest, since: TemporalQuery) {
    let _ = client.entities().query().ordering(ordering::by("speed")).overlapping_pages();
    let _ = client.entities().query().offset(10).overlapping_pages();
    let _ = client.entities().query().locality(Locality::Distributed).overlapping_pages();
    let _ = client.entities().query().entity_map(entity_map).overlapping_pages();
    let _ = client.temporal().query(since).offset(10).overlapping_pages();
    let _ = client.entities().query_projected().overlapping_pages();
}

fn main() {}
