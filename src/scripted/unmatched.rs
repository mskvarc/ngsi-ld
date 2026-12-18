//! What a script does with a request no expectation matches.

/// What a script does with a request no expectation matches, besides answering it with an `OperationNotSupported`
/// problem and keeping it for [`Script::received`](crate::scripted::Script::received).
///
/// A context source receives requests that are not its test's: a broker forwards the discovery of entity types and
/// attributes to every context source of a tenant whose registration supports it (NGSI-LD clauses 5.7.5 to 5.7.10), so
/// a source registered in a tenant other clients use receives the discoveries they make. A script answering as such a
/// source tolerates the requests it does not expect, and its expectations still say what it must receive.
///
/// The enum is `#[non_exhaustive]`: a script may come to treat a request it does not expect in other ways.
///
/// ```
/// use ngsi_ld::scripted::Unmatched;
///
/// assert_eq!(Unmatched::default(), Unmatched::Reported);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Unmatched {
    /// [`Script::verify`](crate::scripted::Script::verify) reports it.
    #[default]
    Reported,
    /// [`Script::verify`](crate::scripted::Script::verify) does not report it.
    Tolerated,
}
