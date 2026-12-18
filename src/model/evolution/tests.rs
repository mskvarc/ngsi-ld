use crate::model::{
    DateTime,
    DocumentError,
    Input,
    Lossless,
    evolution::{TemporalEntity, read::read_temporal_entity},
    reader::parse_json,
};

/// A `DateTime` from its lexical form.
fn time(text: &str) -> DateTime {
    text.parse().unwrap()
}

/// A vehicle whose members besides `id` and `type` are `members`, written as given.
fn vehicle_with(members: &str) -> String {
    format!(r#"{{"id":"urn:ngsi-ld:Vehicle:B9211","type":"Vehicle",{members}}}"#)
}

/// Reads a temporal entity a client sends, in `form`.
fn read_request(text: &str, form: Lossless) -> Result<TemporalEntity<Input>, DocumentError> {
    read_temporal_entity(parse_json(text)?, form)
}

mod aggregated;
mod bodies;
mod entities;
mod input;
mod instance_ids;
mod ranges;
mod request_instances;
mod scope;
mod simplified;
mod spelling;
