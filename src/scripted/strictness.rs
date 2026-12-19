//! How closely a received request must follow the request an expectation renders.

/// How closely a received request must follow the request of an expectation.
///
/// At either strictness, a JSON body's `geoQ` is compared as the geoquery it holds, so `coordinates` written as an
/// array and as the string holding it (NGSI-LD Table 5.2.13-1) are the same, and a member the binding of the operation
/// implies, such as the `id` of the subscription an update names and the `type` of its fragment, is compared only
/// when the received body writes it.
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
