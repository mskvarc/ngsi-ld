//! The compile-time check that a type is shared between threads and owns what it holds.

/// Compiles only for a type shared between threads and owning what it holds.
pub(crate) const fn shareable<T: Send + Sync + 'static>() {}
