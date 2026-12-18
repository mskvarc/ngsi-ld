//! A geoquery in a request (NGSI-LD clauses 4.10 and 5.2.13): the `georel`, `geometry`, `coordinates` and
//! `geoproperty` parameters of Query Entities and Purge Entities (Tables 6.4.3.2-1 and 6.4.3.3-1), or the `geoQ`
//! member of a `Query` body.

use crate::{
    http::{QueryParameter, query_string::QueryString},
    query::geoquery::GeoQuery,
};
use jstrict::Print;

/// Adds the parameters to a query string: `coordinates` is the compact JSON of the reference geometry's
/// coordinates, as clause 4.10 example 1 writes it (`coordinates=[8,40]`).
pub(crate) fn push_query(query: &mut QueryString, geoquery: &GeoQuery) {
    query.push_geo_relation(QueryParameter::Georel, geoquery.relation());
    query.push(QueryParameter::Geometry, geoquery.geometry().type_name());
    query.push(QueryParameter::Coordinates, geoquery.geometry().coordinates_json().compact_print());
    query.push_some(QueryParameter::Geoproperty, geoquery.geoproperty());
}
