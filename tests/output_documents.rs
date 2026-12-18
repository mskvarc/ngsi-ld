//! The documents a broker or a context source sends, built and read in typed form, as a scripted broker, a context
//! source or the test of a notification receiver does: output entities and attributes (clause 5.2.2), temporal
//! evolutions (clauses 4.5.7 to 4.5.9 and 4.5.19), notifications (clause 5.3), and inline joins as deep as
//! `joinLevel` asks (clause 4.5.23.2).

#[cfg(test)]
mod output_documents {
    mod deep_nesting;
    mod linked_entities;
    mod notifications;
    mod output_entities;
    mod temporal_output;
}
