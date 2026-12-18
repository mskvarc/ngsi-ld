//! The `EntityMap` fragment (clauses 5.2.39 and 5.14.2), as Update `EntityMap` sends it.

use crate::registration::EntityMapFragment;

#[test]
fn a_fragment_that_moves_the_expiry_writes_its_type_then_the_expiry() {
    let fragment = EntityMapFragment::new("2030-01-01T00:00:00Z".parse().unwrap());
    insta::assert_snapshot!(fragment.render(), @r#"{"type":"EntityMap","expiresAt":"2030-01-01T00:00:00Z"}"#);
}

#[test]
fn a_fragment_that_leaves_the_expiry_writes_its_type_alone() {
    insta::assert_snapshot!(EntityMapFragment::default().render(), @r#"{"type":"EntityMap"}"#);
}
