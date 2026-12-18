//! An expectation is answered only with an outcome of its own operation: Query Entities reads a page, never the
//! outcome of Create Entity.

use ngsi_ld::{
    http::{CreateOutcome, headers::OptionalHeader, operation::QueryEntities},
    model::Lossless,
    query::SelectorType,
    scripted::{Answer, Expectation},
};

fn main() {
    let vehicles: SelectorType = "Vehicle".parse().unwrap();
    let query = QueryEntities::builder().entity_type(&vehicles).format(Lossless::Normalized).build();
    let created = CreateOutcome::Created {
        location: OptionalHeader::Absent,
    };
    let _ = Expectation::of(&query).answer(Answer::outcome(created));
}
