//! Entity ordering in a request (NGSI-LD clauses 4.23 and 5.2.43): the `orderBy`, `collation`, `orderFrom` and
//! `orderGeometry` parameters of Query Entities (Table 6.4.3.2-1); its `Query` body carries the `ordering` member
//! [`EntityOrdering`] writes itself.

use crate::{
    http::{QueryParameter, query_string::QueryString},
    query::ordering::EntityOrdering,
};
use jstrict::Print;

/// Adds the parameters to a query string. `orderGeometry` is left out for a point, the default (Table 5.2.43-1),
/// as clause 4.23.3 example 8 writes it.
pub(crate) fn push_query(query: &mut QueryString, ordering: &EntityOrdering) {
    query.push_order_by(QueryParameter::OrderBy, ordering.order_by());
    query.push_some(QueryParameter::Collation, ordering.collation());
    if let Some(origin) = ordering.origin() {
        if !origin.is_point() {
            query.push(QueryParameter::OrderGeometry, origin.type_name());
        }
        query.push(QueryParameter::OrderFrom, origin.coordinates_json().compact_print());
    }
}
