use crate::scripted::{RemoteContextError, RemoteContexts};
use pretty_assertions::assert_eq;
use url::Url;

fn fleet() -> RemoteContexts {
    RemoteContexts::new(Url::parse("http://contexts.test/fleet/").unwrap())
}

fn segments(names: &[&str]) -> Vec<Vec<u8>> {
    names.iter().map(|name| name.as_bytes().to_vec()).collect()
}

#[test]
fn a_relative_path_resolves_below_the_base_url_with_its_decoded_segments() {
    let (url, below) = fleet().resolve("cars/vehicle%20v2.jsonld").unwrap();
    assert_eq!(url.as_str(), "http://contexts.test/fleet/cars/vehicle%20v2.jsonld");
    assert_eq!(below, segments(&["cars", "vehicle v2.jsonld"]));
}

#[test]
fn an_absolute_path_or_url_below_the_base_url_resolves_as_the_relative_one() {
    let contexts = fleet();
    let relative = contexts.resolve("vehicle.jsonld").unwrap();
    assert_eq!(contexts.resolve("/fleet/vehicle.jsonld").unwrap(), relative);
    assert_eq!(contexts.resolve("http://contexts.test/fleet/vehicle.jsonld").unwrap(), relative);
    assert_eq!(contexts.resolve("cars/../vehicle.jsonld").unwrap(), relative);
}

#[test]
fn the_empty_path_is_the_base_url_itself() {
    let (url, below) = fleet().resolve("").unwrap();
    assert_eq!(url.as_str(), "http://contexts.test/fleet/");
    assert_eq!(below, segments(&[""]));
}

#[test]
fn a_path_outside_the_base_url_or_on_another_origin_is_refused() {
    let contexts = fleet();
    for path in [
        "../vehicle.jsonld",
        "/vehicle.jsonld",
        "http://other.test/fleet/vehicle.jsonld",
        "https://contexts.test/fleet/vehicle.jsonld",
        "http://contexts.test:8080/fleet/vehicle.jsonld",
    ] {
        assert!(matches!(contexts.resolve(path), Err(RemoteContextError::Outside { .. })), "{path}");
    }
}

#[test]
fn a_path_with_a_query_or_a_fragment_is_refused() {
    let contexts = fleet();
    for path in ["vehicle.jsonld?v=2", "vehicle.jsonld#speed"] {
        let Err(RemoteContextError::Outside { url }) = contexts.resolve(path) else {
            panic!("{path} was resolved");
        };
        assert_eq!(url.as_str(), format!("http://contexts.test/fleet/{path}"));
    }
}

#[test]
fn below_a_base_url_without_a_last_slash_a_path_resolves_beside_it_and_is_refused() {
    let contexts = RemoteContexts::new(Url::parse("http://contexts.test/fleet").unwrap());
    let Err(RemoteContextError::Outside { url }) = contexts.resolve("vehicle.jsonld") else {
        panic!("a path beside the base URL was resolved");
    };
    assert_eq!(url.as_str(), "http://contexts.test/vehicle.jsonld");
    let (url, below) = contexts.resolve("fleet/vehicle.jsonld").unwrap();
    assert_eq!(url.as_str(), "http://contexts.test/fleet/vehicle.jsonld");
    assert_eq!(below, segments(&["vehicle.jsonld"]));
}

#[test]
fn a_path_that_is_no_url_reference_is_refused() {
    assert!(matches!(fleet().resolve("http://[::1"), Err(RemoteContextError::Path(_))));
}
