//! A page carries a `@context` of its own only as a `GeoJSON` `FeatureCollection`: the builder of a page of entities,
//! a JSON array, has no member for it.

use iri_rs::IriRefBuf;
use ngsi_ld::{
    http::Page,
    model::{Context, Entity, Lossless, Output},
};

fn main() {
    let vehicle = Entity::<Output>::parse(r#"{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle"}"#, Lossless::Normalized).unwrap();
    let context = Context::from(IriRefBuf::new("https://example.org/context.jsonld".to_owned()).unwrap());
    let _ = Page::builder().items([vehicle]).context(context).build();
}
