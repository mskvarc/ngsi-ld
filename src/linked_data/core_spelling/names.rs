//! What a key, an `@type` value or an `@id` value expands to under a context (W3C JSON-LD 1.1 API section 5.2.2).

use iri_rs::IriBuf;
use jsonld::{
    BlankIdBuf,
    Environment,
    Id,
    NoLoader,
    Term,
    ValidId,
    context_processing::algorithm::{Action, MalformedIri, expand_iri_simple, expand_property_key, expand_type_value},
    rdfx::vocabulary,
    syntax::{Keyword, Nullable},
};

/// What a string expands to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Expansion {
    /// A keyword: the keyword itself, or an alias of it.
    Keyword(Keyword),
    /// An IRI.
    Iri(String),
    /// Anything else, such as a blank node identifier or a term defined as `null`: what JSON-LD reads it as is no
    /// keyword and no IRI.
    Other,
}

impl Expansion {
    /// The expansion of the JSON-LD processor's result.
    fn of(term: Option<&Term<IriBuf, BlankIdBuf>>) -> Expansion {
        match term {
            Some(Term::Keyword(keyword)) => Expansion::Keyword(*keyword),
            Some(Term::Id(Id::Valid(ValidId::Iri(iri)))) => Expansion::Iri(iri.as_str().to_owned()),
            Some(Term::Id(Id::Valid(ValidId::Blank(_)) | Id::Invalid(_)) | Term::Null) | None => Expansion::Other,
        }
    }
}

/// What `key` expands to as the key of a member (step 13.2 of section 5.1.2).
pub(super) fn key(context: &jsonld::Context<IriBuf, BlankIdBuf>, key: &str) -> Expansion {
    // `Action::Keep` accepts what `@vocab` expands to, so `RejectVocab` is reached only by a policy this call does not
    // use.
    Expansion::of(
        expand_property_key(vocabulary::no_vocabulary_mut(), context, key, Action::Keep)
            .ok()
            .flatten()
            .as_deref(),
    )
}

/// What `value` expands to as an `@type` value, or as the value of a member whose term maps to `@vocab` (steps
/// 13.4.4.4 of section 5.1.2 and 2 of section 5.3.2).
pub(super) fn type_value(context: &jsonld::Context<IriBuf, BlankIdBuf>, value: &str) -> Expansion {
    Expansion::of(
        expand_type_value(vocabulary::no_vocabulary_mut(), context, value, Action::Keep)
            .ok()
            .flatten()
            .as_deref(),
    )
}

/// The IRI `value` expands to as an `@id` value, or as the value of a member whose term maps to `@id`, when it expands
/// to one: a compact IRI through its prefix, a relative reference against the base IRI of the context (steps 13.4.3.2
/// of section 5.1.2 and 1 of section 5.3.2).
pub(super) fn identifier(context: &jsonld::Context<IriBuf, BlankIdBuf>, value: &str) -> Option<String> {
    let expanded = expand_iri_simple::<MalformedIri, _, NoLoader, ()>(
        &mut Environment {
            vocabulary: vocabulary::no_vocabulary_mut(),
            loader: &NoLoader,
            warnings: &mut (),
        },
        context,
        Nullable::Some(value.into()),
        true,
        None,
    );
    match Expansion::of(expanded.ok().flatten().as_deref()) {
        Expansion::Iri(iri) => Some(iri),
        Expansion::Keyword(_) | Expansion::Other => None,
    }
}
