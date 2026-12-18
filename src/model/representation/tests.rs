//! Attributes, the concise parsing rules, entities and fragments, one module per concern, and the timestamp they
//! share.

use crate::model::{DateTime, DocumentError, Entity, Input, Lossless, reader::parse_json, representation::read::read_entity};

/// The `observedAt` the attributes and fragments of these tests carry.
fn observed() -> DateTime {
    "2022-03-14T12:51:02.000Z".parse().unwrap()
}

/// Reads an entity a client sends, in `form`.
fn read_request(text: &str, form: Lossless) -> Result<Entity<Input>, DocumentError> {
    read_entity(parse_json(text)?, form)
}

mod attribute_forms;
mod concise_reading;
mod deletions;
mod entities;
mod fragments_for_entity;
mod instances;
mod keyword_aliases;
mod output_members;
mod projected;
mod proof;
mod requests;
