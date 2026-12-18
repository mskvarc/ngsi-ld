//! How closely a received request must follow the request an expectation renders.

/// How closely a received request must follow the request of an expectation.
///
/// The enum is exhaustive: a request is matched partly or exactly.
///
/// ```
/// use ngsi_ld::scripted::Strictness;
///
/// assert_eq!(Strictness::default(), Strictness::Partial);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Strictness {
    /// The method, the path and the `@context` the request names (NGSI-LD clause 6.3.5) are equal; every parameter
    /// of the expectation is present with an equal value, and other parameters are ignored; the `NGSILD-Tenant`,
    /// `NGSILD-Snapshot`, `NGSILD-EntityMap` and `Content-Type` of the expectation are present and equal; and the body
    /// of the expectation is a JSON subset of the body received: the received object holds every member of the
    /// expected object, with a value of which the expected value is a subset, and arrays and other values are equal. A
    /// body that is not JSON compares as bytes, equal or not.
    #[default]
    Partial,
    /// What [`Partial`](Self::Partial) requires, the same set of parameters, equal bodies, and the same
    /// `NGSILD-Tenant`, `NGSILD-Snapshot` and `NGSILD-EntityMap`, present or absent.
    Exact,
}
