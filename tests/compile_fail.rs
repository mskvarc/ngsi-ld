//! What the strict API refuses at compile time.

#[test]
fn rejected_at_compile_time() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/*.rs");
}

/// The cases that name the HTTP binding, which only exists with the `http` feature, and the cases whose
/// diagnostics name a private module's type: rustc writes that path with the crate name only when the `http`
/// feature adds a second `subscription` module, so their expected output is the one of that feature.
#[cfg(feature = "http")]
#[test]
fn rejected_at_compile_time_by_the_binding() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/client/*.rs");
}

/// What the builders of the responses of the HTTP binding refuse: a `@context` of the body as a whole on a page that is
/// not a `FeatureCollection`.
#[cfg(feature = "http")]
#[test]
fn response_builders_reject_what_the_body_cannot_carry_at_compile_time() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/http/*.rs");
}

/// The answers of a scripted expectation, which are outcomes of its own operation only.
#[cfg(feature = "scripted")]
#[test]
fn answers_of_another_operation_are_rejected_at_compile_time() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/scripted/*.rs");
}
