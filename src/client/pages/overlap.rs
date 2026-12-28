//! Where each page of a walk over overlapping pages starts, and where the walk ends.

use crate::{http::Page, model::EntityId};
use std::collections::HashSet;

/// The most entities a page shares with the page before it.
///
/// It is how many entities may be deleted between two requests before the walk needs another one. Whatever its value,
/// a page that shares no entity is asked for again from further back.
const WIDEST: u32 = 20;

/// How many setbacks in a row the walk takes before it is given up.
///
/// Changes of the entities set a walk back once or twice. A broker whose pages do not follow the offset and the order asked
/// for sets it back at every request.
const PATIENCE: u8 = 10;

/// The broker says that more entities follow, but its pages do not lead on from the ones handed out before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct NoOverlap;

/// How far a walk over the entities of a query, ordered by `id`, has come.
///
/// The pages are asked for by their offset (NGSI-LD clause 5.5.9.2), and an entity created or deleted between two
/// requests moves the ones after it to another offset (clause 5.5.9.1). Their order never changes, so a page that holds
/// an entity handed out before leaves no gap: whatever follows that entity in the result is on the page or was handed
/// out too. A page that holds none proves nothing, and the walk goes back.
#[derive(Debug)]
pub(super) struct Overlap {
    /// The ids of the entities handed out.
    seen: HashSet<EntityId>,
    /// The page size asked for, if the query names one.
    limit: Option<u32>,
    /// What the next request is for.
    aim: Aim,
    /// How many entities the walk goes back when the next page holds none handed out before.
    step_back: u32,
    /// How often the walk was set back since a page last brought a new entity.
    setbacks: u8,
}

/// What the next request of a walk is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Aim {
    /// The following entities, from the offset on.
    Following(u32),
    /// The proof that no entity follows the last one handed out, from the offset on.
    End(u32),
    /// Nothing: every entity was handed out.
    Nothing,
}

/// Whether more entities follow a page, as far as the page tells (clause 5.5.9.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Continuation {
    /// The page holds as many entities as were asked for.
    Full,
    /// The page holds fewer, which a broker may do to bound the size of a body, and links the next one.
    Linked,
    /// The page holds fewer and links none.
    Unannounced,
}

impl Continuation {
    /// What `page`, which holds `held` entities of the `limit` asked for, tells.
    fn of<I>(page: &Page<I>, held: u32, limit: Option<u32>) -> Continuation {
        if limit.is_some_and(|limit| held >= limit) {
            Continuation::Full
        } else if page.next().is_some() {
            Continuation::Linked
        } else {
            Continuation::Unannounced
        }
    }
}

impl Overlap {
    /// A walk that has asked for no page yet, over pages of at most `limit` entities.
    pub(super) fn new(limit: Option<u32>) -> Overlap {
        Overlap {
            seen: HashSet::new(),
            limit,
            aim: Aim::Following(0),
            step_back: WIDEST,
            setbacks: 0,
        }
    }

    /// The offset to ask for the next page at; `None` when every entity was handed out.
    pub(super) const fn offset(&self) -> Option<u32> {
        match self.aim {
            Aim::Following(offset) | Aim::End(offset) => Some(offset),
            Aim::Nothing => None,
        }
    }

    /// Takes the page asked for at [`offset`](Self::offset), whose items `id` names, and decides what to ask for next.
    ///
    /// Returns the page without the entities handed out before, or `None` when it brings no other. An empty result is
    /// handed out as the empty page it is.
    pub(super) fn read<I>(&mut self, page: Page<I>, id: fn(&I) -> &EntityId) -> Result<Option<Page<I>>, NoOverlap> {
        let Some(offset) = self.offset() else {
            return Ok(None);
        };
        // Before any entity of the page is recorded: one the page holds twice proves nothing.
        let continues = offset == 0 || page.items().iter().any(|item| self.seen.contains(id(item)));
        if !continues {
            return self.go_back(offset).map(|()| None);
        }
        self.step_back = WIDEST;
        // An offset counts no further than `u32::MAX`, whatever a page holds.
        let held = u32::try_from(page.items().len()).unwrap_or(u32::MAX);
        let continuation = Continuation::of(&page, held, self.limit);
        // The entities go to the caller, so the walk keeps its own copy of their ids.
        let page = page.retaining(|item| self.seen.insert(id(item).clone()));
        if !page.items().is_empty() {
            self.setbacks = 0;
            self.aim = after_new_entities(offset, held, continuation);
            return Ok(Some(page));
        }
        self.aim = self.after_known_entities(offset, held, continuation);
        match self.offset() {
            None => Ok(self.seen.is_empty().then_some(page)),
            // The entities before a known one are known too, but for those created since, so a page of known entities
            // hardly ends further on than there are known ones.
            Some(following) if following > offset && u64::from(offset) + u64::from(held) <= self.known() => Ok(None),
            Some(_) => self.set_back().map(|()| None),
        }
    }

    /// How many entities were handed out.
    fn known(&self) -> u64 {
        u64::try_from(self.seen.len()).unwrap_or(u64::MAX)
    }

    /// Counts a page that did not lead the walk on, and gives the walk up when there were too many in a row.
    const fn set_back(&mut self) -> Result<(), NoOverlap> {
        self.setbacks += 1;
        if self.setbacks < PATIENCE {
            return Ok(());
        }
        // The caller may resume the walk, which then takes as many again.
        self.setbacks = 0;
        Err(NoOverlap)
    }

    /// Moves the next request before `offset`, further each time in a row, down to the start of the result, before
    /// which nothing can be skipped. However many steps it takes, it is one setback.
    const fn go_back(&mut self, offset: u32) -> Result<(), NoOverlap> {
        let first = self.step_back == WIDEST;
        let offset = offset.saturating_sub(self.step_back);
        self.step_back = self.step_back.saturating_mul(2);
        self.aim = match self.aim {
            Aim::Following(_) => Aim::Following(offset),
            Aim::End(_) => Aim::End(offset),
            Aim::Nothing => Aim::Nothing,
        };
        if first { self.set_back() } else { Ok(()) }
    }

    /// What to ask for after a page at `offset` whose `held` entities were all handed out before.
    ///
    /// A page that starts well before the last entity handed out may have been cut before the entities that follow it, so
    /// the walk ends only at a page asked for from that entity on, or from further back once it was deleted.
    const fn after_known_entities(&self, offset: u32, held: u32, continuation: Continuation) -> Aim {
        match continuation {
            Continuation::Full => Aim::Following(overlapping(offset, held)),
            Continuation::Linked => Aim::Following(from_last(offset, held)),
            Continuation::Unannounced => match self.aim {
                Aim::Following(_) if held > 1 => Aim::End(from_last(offset, held)),
                Aim::Following(_) | Aim::End(_) | Aim::Nothing => Aim::Nothing,
            },
        }
    }
}

/// What to ask for after a page at `offset` that holds `held` entities, new ones among them.
const fn after_new_entities(offset: u32, held: u32, continuation: Continuation) -> Aim {
    match continuation {
        Continuation::Full | Continuation::Linked => Aim::Following(overlapping(offset, held)),
        Continuation::Unannounced => Aim::End(from_last(offset, held)),
    }
}

/// The offset of a page whose first entities are the last ones of the page of `held` entities at `offset`: up to
/// [`WIDEST`] of them, and no more than half, so that small pages bring new entities too.
const fn overlapping(offset: u32, held: u32) -> u32 {
    let shared = match held / 2 {
        0 => 1,
        half if half < WIDEST => half,
        _ => WIDEST,
    };
    offset.saturating_add(held.saturating_sub(shared))
}

/// The offset of the last of the `held` entities of the page at `offset`.
const fn from_last(offset: u32, held: u32) -> u32 {
    offset.saturating_add(held.saturating_sub(1))
}

#[cfg(test)]
mod tests;
