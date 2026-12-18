//! The contexts in force in the parts of a document: a context, and the contexts the scoped contexts of its terms
//! lead to, processed once (W3C JSON-LD 1.1 API section 5.1.2, steps 7, 8 and 11).
//!
//! A user `@context` carries no scoped context (NGSI-LD clause 5.5.7), so the scoped contexts are those of the Core
//! `@context` and of the contexts it imports, and processing them reaches a fixed set of contexts.

use crate::linked_data::{JsonLdError, ProcessingError, RemoteContextLoader, active_context::processing_error, core_context::CoreContextLoader};
use iri_rs::IriBuf;
use jsonld::{
    BlankIdBuf,
    Id,
    Process,
    Term,
    ValidId,
    context::BindingRef,
    context_processing::Options,
    rdfx::vocabulary,
    syntax::{Context as SyntaxContext, ErrorCode, Keyword},
    warning::WarningBuf,
};
use std::{
    collections::{HashMap, hash_map::Entry},
    hash::Hash,
};

/// How many contexts a context and the scoped contexts of its terms may lead to: a bound on scoped contexts that lead
/// to further ones.
const MAX_SCOPES: usize = 64;

/// A context in force in part of a document.
pub(super) struct Scope {
    /// The context.
    context: jsonld::Context<IriBuf, BlankIdBuf>,
    /// The scope in force in a node object nested in a value of this one: the scope before a type-scoped context,
    /// which does not propagate (step 7); `None` when this scope propagates.
    previous: Option<ScopeId>,
    /// The scopes the scoped contexts of its terms lead to, when a member names the term (step 8).
    by_property: HashMap<String, ScopeId>,
    /// The scopes the scoped contexts of its terms lead to, when an `@type` value names the term (step 11).
    by_type: HashMap<String, ScopeId>,
    /// The term each IRI is written as: the shortest of the terms that map to it, then the least (section 6.2.1).
    terms: HashMap<String, String>,
    /// The term each keyword is written as, chosen the same way, when the context defines an alias for it.
    keywords: HashMap<Keyword, String>,
}

impl Scope {
    /// The scope of `context`, which returns to `previous` in nested node objects.
    fn new(context: jsonld::Context<IriBuf, BlankIdBuf>, previous: Option<ScopeId>) -> Scope {
        let mut terms = HashMap::new();
        let mut keywords = HashMap::new();
        for binding in context.definitions() {
            let BindingRef::Normal(term, definition) = binding else {
                continue;
            };
            if definition.reverse_property {
                continue;
            }
            match definition.value.as_deref() {
                Some(Term::Id(Id::Valid(ValidId::Iri(iri)))) => prefer(&mut terms, iri.as_str().to_owned(), term.as_str()),
                Some(Term::Keyword(keyword)) => prefer(&mut keywords, *keyword, term.as_str()),
                Some(Term::Id(Id::Valid(ValidId::Blank(_)) | Id::Invalid(_)) | Term::Null) | None => {}
            }
        }
        Scope {
            context,
            previous,
            by_property: HashMap::new(),
            by_type: HashMap::new(),
            terms,
            keywords,
        }
    }

    /// The terms of the scope that carry a scoped context, with that context and the URL it is resolved against.
    fn scoped_terms(&self) -> Vec<(String, SyntaxContext, Option<IriBuf>)> {
        self.context
            .definitions()
            .into_iter()
            .filter_map(|binding| match binding {
                BindingRef::Normal(term, definition) => definition
                    .context
                    .as_deref()
                    // Clone: the scope keeps its definitions, and each scoped context is processed on its own.
                    .map(|local| (term.as_str().to_owned(), local.clone(), definition.base_url.clone())),
                BindingRef::Type(_) => None,
            })
            .collect()
    }
}

/// Keeps `term` in `chosen` under `key` when it is shorter than the term there, or as long and less.
fn prefer<K: Eq + Hash>(chosen: &mut HashMap<K, String>, key: K, term: &str) {
    match chosen.entry(key) {
        Entry::Occupied(mut occupied) => {
            let current = occupied.get();
            if (term.len(), term) < (current.len(), current.as_str()) {
                occupied.insert(term.to_owned());
            }
        }
        Entry::Vacant(vacant) => {
            vacant.insert(term.to_owned());
        }
    }
}

/// A scope of [`Scopes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ScopeId(usize);

impl ScopeId {
    /// The context the scopes were built from.
    const ROOT: ScopeId = ScopeId(0);
}

/// Where a part of a document stands: the scope it is read in, and the scope it is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Position {
    /// The scope of the active context the document was compacted against.
    pub(super) read: ScopeId,
    /// The scope of the Core `@context`.
    pub(super) core: ScopeId,
}

impl Position {
    /// The top of a document.
    pub(super) const ROOT: Position = Position {
        read: ScopeId::ROOT,
        core: ScopeId::ROOT,
    };
}

/// A context and the contexts the scoped contexts of its terms lead to.
pub(super) struct Scopes {
    /// The context the scopes were built from, [`ScopeId::ROOT`].
    root: Scope,
    /// The others, the first being `ScopeId(1)`.
    nested: Vec<Scope>,
}

impl Scopes {
    /// The scopes of `root`: every scoped context its terms carry, as a property and as a type, processed over the
    /// scope whose term carries it, and so on for the scopes that leads to, the same context reached twice being one
    /// scope.
    ///
    /// # Errors
    ///
    /// Returns [`ProcessingError`] when a scoped context does not process, or when they lead to more than a bound of
    /// contexts.
    pub(super) async fn build<L: RemoteContextLoader>(
        root: jsonld::Context<IriBuf, BlankIdBuf>,
        loader: &CoreContextLoader<'_, L>,
    ) -> Result<Scopes, ProcessingError<L::Error>> {
        let mut scopes = Scopes {
            root: Scope::new(root, None),
            nested: Vec::new(),
        };
        let mut next = 0;
        while next <= scopes.nested.len() {
            let parent = ScopeId(next);
            for (term, local, base) in scopes.scope(parent).scoped_terms() {
                let options = Options::default().with_override();
                // Clone: the scoped context is processed once as a property's and once as a type's.
                let property = scopes.process(parent, &local, base.clone(), options, loader).await?;
                let typed = scopes.process(parent, &local, base, options.without_propagation(), loader).await?;
                if let Some(scope) = scopes.scope_mut(parent) {
                    // Clone: the term names the scope it leads to in both maps.
                    scope.by_property.insert(term.clone(), property);
                    scope.by_type.insert(term, typed);
                }
            }
            next += 1;
        }
        Ok(scopes)
    }

    /// Processes `local` over the context of `parent` with `options`, and returns the scope of the result.
    async fn process<L: RemoteContextLoader>(
        &mut self,
        parent: ScopeId,
        local: &SyntaxContext,
        base: Option<IriBuf>,
        options: Options,
        loader: &CoreContextLoader<'_, L>,
    ) -> Result<ScopeId, ProcessingError<L::Error>> {
        // Warnings report terms JSON-LD drops; the context is what remains, so they are not surfaced.
        let mut warnings = WarningBuf::new();
        let processed = local
            .process_full(vocabulary::no_vocabulary_mut(), self.context(parent), loader, base, options, &mut warnings)
            .await
            .map_err(processing_error)?
            .into_processed();
        if let Some(existing) = self.find(&processed) {
            return Ok(existing);
        }
        if self.nested.len() + 1 >= MAX_SCOPES {
            return Err(ProcessingError::Processing(JsonLdError::processing(ErrorCode::ContextOverflow)));
        }
        let previous = processed.previous_context().map(|previous| self.find(previous).unwrap_or(parent));
        self.nested.push(Scope::new(processed, previous));
        Ok(ScopeId(self.nested.len()))
    }

    /// The scope whose context equals `context`, if there is one.
    fn find(&self, context: &jsonld::Context<IriBuf, BlankIdBuf>) -> Option<ScopeId> {
        if self.root.context == *context {
            return Some(ScopeId::ROOT);
        }
        self.nested.iter().position(|scope| scope.context == *context).map(|index| ScopeId(index + 1))
    }

    /// The scope `at`.
    fn scope(&self, at: ScopeId) -> &Scope {
        at.0.checked_sub(1).and_then(|index| self.nested.get(index)).unwrap_or(&self.root)
    }

    /// The scope `at`, to change.
    fn scope_mut(&mut self, at: ScopeId) -> Option<&mut Scope> {
        match at.0.checked_sub(1) {
            Some(index) => self.nested.get_mut(index),
            None => Some(&mut self.root),
        }
    }

    /// The context of the scope `at`.
    pub(super) fn context(&self, at: ScopeId) -> &jsonld::Context<IriBuf, BlankIdBuf> {
        &self.scope(at).context
    }

    /// The scope in force in a node object nested in a value of `at`.
    pub(super) fn nested_node(&self, at: ScopeId) -> ScopeId {
        self.scope(at).previous.unwrap_or(at)
    }

    /// The scope in force in the value of a member named by `term`, read in `at`.
    pub(super) fn property(&self, at: ScopeId, term: &str) -> ScopeId {
        self.scope(at).by_property.get(term).copied().unwrap_or(at)
    }

    /// The scope in force in a node object of type `term`, read in `at`.
    pub(super) fn typed(&self, at: ScopeId, term: &str) -> ScopeId {
        self.scope(at).by_type.get(term).copied().unwrap_or(at)
    }

    /// The term `at` writes the IRI `iri` as, if it has one.
    pub(super) fn term(&self, at: ScopeId, iri: &str) -> Option<&str> {
        self.scope(at).terms.get(iri).map(String::as_str)
    }

    /// How `at` writes `keyword`: as the term it defines for it, or as the keyword.
    pub(super) fn keyword(&self, at: ScopeId, keyword: Keyword) -> &str {
        self.scope(at).keywords.get(&keyword).map_or_else(|| keyword.into_str(), String::as_str)
    }
}
