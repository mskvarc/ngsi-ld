use crate::{
    client::pages::overlap::{NoOverlap, Overlap, PATIENCE, WIDEST},
    http::Page,
    model::EntityId,
};
use pretty_assertions::assert_eq;
use std::collections::{BTreeSet, HashMap, HashSet};
use url::Url;

/// Which pages a broker links the next one from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Links {
    /// Every page but the last (clause 5.5.9.1).
    WhereMoreFollows,
    /// Every page as large as asked for, also the last.
    WherePageIsFull,
    /// None.
    Nowhere,
}

/// What a broker answers when the offset lies past the end of the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PastTheEnd {
    /// No entity.
    Nothing,
    /// The last entity (Table 6.3.10-2).
    TheLast,
}

/// A broker that holds entities named by numbers and returns them in that order.
#[derive(Debug, Clone)]
struct Broker {
    entities: BTreeSet<u32>,
    links: Links,
    past_the_end: PastTheEnd,
    /// The most entities it puts on a page, whatever is asked for.
    largest_page: usize,
}

impl Broker {
    fn holding(entities: impl IntoIterator<Item = u32>) -> Broker {
        Broker {
            entities: entities.into_iter().collect(),
            links: Links::WhereMoreFollows,
            past_the_end: PastTheEnd::Nothing,
            largest_page: 1000,
        }
    }

    fn page(&self, offset: u32, limit: Option<u32>) -> Page<EntityId> {
        let offset = offset as usize;
        let last = self.entities.len().saturating_sub(1);
        let start = if self.past_the_end == PastTheEnd::TheLast { offset.min(last) } else { offset };
        let asked = limit.map_or(self.largest_page, |limit| limit as usize);
        let items: Vec<EntityId> = self
            .entities
            .iter()
            .skip(start)
            .take(asked.min(self.largest_page))
            .map(|&number| id(number))
            .collect();
        let linked = match self.links {
            Links::WhereMoreFollows => start + items.len() < self.entities.len(),
            Links::WherePageIsFull => items.len() == asked,
            Links::Nowhere => false,
        };
        Page::builder().items(items).maybe_next(linked.then(next_link)).build()
    }
}

fn id(number: u32) -> EntityId {
    format!("urn:ngsi-ld:Vehicle:{number:06}").parse().unwrap()
}

fn next_link() -> Url {
    Url::parse("http://broker.test/ngsi-ld/v1/entities?type=Vehicle&offset=1").unwrap()
}

/// The entities a walk over `broker` hands out, in that order, and the offsets it asked at; `meanwhile` changes the
/// broker after each request.
fn walk(mut broker: Broker, limit: Option<u32>, mut meanwhile: impl FnMut(&mut Broker, usize)) -> (Vec<EntityId>, Vec<u32>) {
    let mut overlap = Overlap::new(limit);
    let mut handed_out = Vec::new();
    let mut offsets = Vec::new();
    while let Some(offset) = overlap.offset() {
        offsets.push(offset);
        assert!(offsets.len() < 20_000, "the walk does not end");
        if let Some(page) = overlap.read(broker.page(offset, limit), |id| id).unwrap() {
            handed_out.extend(page.into_items());
        }
        meanwhile(&mut broker, offsets.len());
    }
    (handed_out, offsets)
}

fn undisturbed(broker: Broker, limit: Option<u32>) -> (Vec<EntityId>, Vec<u32>) {
    walk(broker, limit, |_, _| {})
}

fn ids(numbers: impl IntoIterator<Item = u32>) -> Vec<EntityId> {
    numbers.into_iter().map(id).collect()
}

#[test]
fn every_entity_is_handed_out_once_in_order_however_the_broker_links_and_cuts_its_pages() {
    for links in [Links::WhereMoreFollows, Links::WherePageIsFull, Links::Nowhere] {
        for past_the_end in [PastTheEnd::Nothing, PastTheEnd::TheLast] {
            for largest_page in [2, 3, 7, 30, 1000] {
                for limit in [None, Some(2), Some(3), Some(10), Some(41), Some(100)] {
                    for size in [0, 1, 2, 3, 19, 20, 21, 40, 41, 100, 101, 250] {
                        let broker = Broker {
                            links,
                            past_the_end,
                            largest_page,
                            ..Broker::holding(0..size)
                        };
                        let (handed_out, _) = undisturbed(broker, limit);
                        assert_eq!(handed_out, ids(0..size), "{links:?} {past_the_end:?} {largest_page} {limit:?} {size}");
                    }
                }
            }
        }
    }
}

#[test]
fn full_pages_share_twenty_entities_and_the_last_request_starts_at_the_last_entity() {
    let (_, offsets) = undisturbed(Broker::holding(0..250), Some(100));
    assert_eq!(offsets, [0, 80, 160, 249]);
}

#[test]
fn a_last_page_that_is_full_takes_one_request_more() {
    let (_, offsets) = undisturbed(Broker::holding(0..100), Some(100));
    assert_eq!(offsets, [0, 80, 99]);
}

#[test]
fn a_page_of_the_last_entity_alone_is_the_end_already() {
    let (_, offsets) = undisturbed(Broker::holding(0..4), Some(2));
    assert_eq!(offsets, [0, 1, 2, 3]);
}

#[test]
fn small_pages_share_no_more_than_half_of_their_entities() {
    let (_, offsets) = undisturbed(Broker::holding(0..12), Some(5));
    assert_eq!(offsets, [0, 3, 6, 9, 11]);
}

#[test]
fn an_empty_result_is_handed_out_as_one_empty_page() {
    let mut overlap = Overlap::new(Some(100));
    let page = overlap.read(Broker::holding([]).page(0, Some(100)), |id| id).unwrap();
    assert_eq!(page.map(Page::into_items), Some(Vec::new()));
    assert_eq!(overlap.offset(), None);
}

#[test]
fn a_page_without_a_known_entity_is_asked_for_from_further_back_until_one_returns() {
    // Of the 420 entities read, 300 are deleted, which moves entity 420 from offset 420 to 120.
    let (handed_out, offsets) = walk(Broker::holding(0..1000), Some(100), |broker, requests| {
        if requests == 5 {
            broker.entities.retain(|&number| number >= 300);
        }
    });
    assert_eq!(handed_out, ids(0..1000));
    // 20, 40, 80 and 160 entities further back, where the page starts with entity 400.
    assert_eq!(offsets[..10], [0, 80, 160, 240, 320, 400, 380, 340, 260, 100]);
}

#[test]
fn a_walk_that_went_far_back_reads_on_over_any_number_of_known_pages() {
    let (handed_out, offsets) = walk(Broker::holding(0..3000), Some(20), |broker, requests| {
        if requests == 200 {
            broker.entities.retain(|&number| number >= 700);
        }
    });
    assert_eq!(handed_out, ids(0..3000));
    // Going back overshoots the 700 entities by several hundred, which are read again ten at a time.
    let known_pages = offsets.len() - 200 - (3000 - 2010) / 10;
    assert!(known_pages > 4 * usize::from(PATIENCE), "{known_pages}");
}

#[test]
fn an_empty_page_after_deletions_is_no_end() {
    // Entities 100 to 109 follow the last one handed out, and move to offsets below the one asked for.
    let (handed_out, _) = walk(Broker::holding(0..100), Some(100), |broker, requests| {
        if requests == 1 {
            broker.entities.retain(|&number| number >= 50);
            broker.entities.extend(100..110);
        }
    });
    assert_eq!(handed_out, ids(0..110));
}

#[test]
fn a_result_replaced_as_a_whole_is_read_from_the_start_again() {
    let (handed_out, _) = walk(Broker::holding(0..100), Some(40), |broker, requests| {
        if requests == 2 {
            broker.entities = (500..600).collect();
        }
    });
    assert_eq!(handed_out, ids((0..60).chain(500..600)));
}

#[test]
fn a_result_deleted_as_a_whole_ends_the_walk() {
    let (handed_out, _) = walk(Broker::holding(0..100), Some(40), |broker, _| broker.entities.clear());
    assert_eq!(handed_out, ids(0..40));
}

#[test]
fn entities_created_among_the_ones_read_do_not_repeat_or_hide_any() {
    let (handed_out, _) = walk(Broker::holding((0..100).map(|number| number * 1000)), Some(10), |broker, requests| {
        broker.entities.insert(u32::try_from(requests).unwrap());
    });
    let handed_out: HashSet<EntityId> = handed_out.into_iter().collect();
    assert!((0..100).all(|number| handed_out.contains(&id(number * 1000))));
}

#[test]
fn an_entity_a_page_holds_twice_is_no_overlap() {
    let mut overlap = Overlap::new(Some(2));
    overlap.read(Broker::holding(0..2).page(0, Some(2)), |id| id).unwrap();
    assert_eq!(overlap.offset(), Some(1));
    let repeating = Page::builder().items([id(5), id(5)]).build();
    assert_eq!(overlap.read(repeating, |id| id), Ok(None));
    assert_eq!(overlap.offset(), Some(0));
}

#[test]
fn an_entity_a_page_holds_twice_is_handed_out_once() {
    let mut overlap = Overlap::new(None);
    let page = overlap.read(Page::builder().items([id(5), id(5)]).build(), |id| id).unwrap();
    assert_eq!(page.map(Page::into_items), Some(vec![id(5)]));
}

/// Reads `page` at every offset until the walk gives up, and answers how many pages that took.
fn pages_until_no_overlap(overlap: &mut Overlap, page: impl Fn(u32) -> Page<EntityId>) -> usize {
    (1..100)
        .find(|_| {
            let offset = overlap.offset().expect("the walk ended without the entities that follow");
            overlap.read(page(offset), |id| id) == Err(NoOverlap)
        })
        .expect("the walk goes on forever")
}

#[test]
fn pages_of_one_entity_that_link_the_next_never_overlap() {
    let broker = Broker {
        largest_page: 1,
        ..Broker::holding(0..5)
    };
    let mut overlap = Overlap::new(Some(100));
    let pages = pages_until_no_overlap(&mut overlap, |offset| broker.page(offset, Some(100)));
    assert_eq!(pages, 1 + usize::from(PATIENCE));
    // The walk stands where it was: another page there continues it.
    let larger = Broker::holding(0..5).page(overlap.offset().unwrap(), Some(100));
    let page = overlap.read(larger, |id| id).unwrap();
    assert_eq!(page.map(Page::into_items), Some(ids(1..5)));
}

#[test]
fn a_broker_that_answers_the_first_page_alone_never_overlaps() {
    let broker = Broker::holding(0..500);
    let mut overlap = Overlap::new(Some(40));
    let pages = pages_until_no_overlap(&mut overlap, |offset| {
        if offset == 0 {
            broker.page(0, Some(40))
        } else {
            Page::builder().items([]).build()
        }
    });
    assert_eq!(pages, 2 * usize::from(PATIENCE));
}

#[test]
fn a_page_of_one_entity_is_asked_for_again_as_it_has_no_other_to_share() {
    let mut overlap = Overlap::new(Some(100));
    let page = Page::builder().items([id(0)]).next(next_link()).build();
    overlap.read(page, |id| id).unwrap();
    assert_eq!(overlap.offset(), Some(0));
}

#[test]
fn a_broker_that_returns_the_first_page_at_every_offset_never_overlaps() {
    let broker = Broker::holding(0..500);
    for limit in [Some(100), None] {
        let mut overlap = Overlap::new(limit);
        let pages = pages_until_no_overlap(&mut overlap, |_| broker.page(0, Some(100)));
        assert_eq!(pages, 1 + usize::from(PATIENCE));
    }
}

#[test]
fn a_broker_that_fills_its_last_page_from_the_start_never_overlaps() {
    let broker = Broker::holding(0..50);
    let mut overlap = Overlap::new(Some(20));
    let pages = pages_until_no_overlap(&mut overlap, |offset| {
        let rest = broker.page(offset, Some(20)).into_items();
        let missing = if rest.is_empty() { 0 } else { 20 - rest.len() };
        Page::builder().items(rest.into_iter().chain(ids(0..50).into_iter().take(missing))).build()
    });
    assert!(pages < 50, "{pages}");
}

#[test]
fn a_broker_that_starts_again_past_the_end_never_overlaps() {
    let broker = Broker::holding(0..500);
    let mut overlap = Overlap::new(Some(100));
    let pages = pages_until_no_overlap(&mut overlap, |offset| {
        Page::builder()
            .items(broker.page(offset % 400, Some(100)).into_items())
            .next(next_link())
            .build()
    });
    assert!(pages < 50, "{pages}");
}

#[test]
fn a_walk_ends_however_the_broker_answers() {
    for seed in 0..200 {
        let mut numbers = Numbers(seed);
        let limit = [None, Some(2), Some(10), Some(100)][numbers.below(4) as usize];
        let mut overlap = Overlap::new(limit);
        let mut pages = 0;
        while overlap.offset().is_some() {
            pages += 1;
            assert!(pages < 5_000, "{seed}: the walk does not end");
            let held = numbers.below(limit.unwrap_or(30) + 1);
            let items: Vec<EntityId> = (0..held).map(|_| id(numbers.below(200))).collect();
            let linked = numbers.below(2) == 1;
            if overlap
                .read(Page::builder().items(items).maybe_next(linked.then(next_link)).build(), |id| id)
                .is_err()
            {
                break;
            }
        }
    }
}

/// A linear congruential generator, so that every run changes the same entities.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, bound: u32) -> u32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        u32::try_from((self.0 >> 33) % u64::from(bound)).unwrap()
    }
}

/// Deletes or creates `changes` of the entities whose number is a multiple of five, below `size`.
fn change_one_in_five(broker: &mut Broker, numbers: &mut Numbers, size: u32, changes: u32) {
    for _ in 0..changes {
        let number = numbers.below(size / 5) * 5;
        if !broker.entities.remove(&number) {
            broker.entities.insert(number);
        }
    }
}

#[test]
fn no_untouched_entity_is_missed_or_repeated_while_one_in_five_changes() {
    const SIZE: u32 = 20_000;
    let untouched: Vec<EntityId> = (0..SIZE).filter(|number| number % 5 != 0).map(id).collect();
    for links in [Links::WhereMoreFollows, Links::WherePageIsFull, Links::Nowhere] {
        for (limit, changes) in [(100, 1), (100, 5), (100, 500), (1000, 50), (1000, 4000)] {
            let mut numbers = Numbers(u64::from(limit * changes));
            let broker = Broker {
                links,
                ..Broker::holding(0..SIZE)
            };
            let (handed_out, _) = walk(broker, Some(limit), |broker, _| change_one_in_five(broker, &mut numbers, SIZE, changes));
            let mut times: HashMap<EntityId, usize> = HashMap::new();
            for id in handed_out {
                *times.entry(id).or_default() += 1;
            }
            assert!(times.values().all(|&times| times == 1), "{links:?} {limit} {changes}");
            let missed = untouched.iter().filter(|id| !times.contains_key(id)).count();
            assert_eq!(missed, 0, "{links:?} {limit} {changes}");
        }
    }
}

#[test]
fn a_walk_without_overlap_misses_untouched_entities_under_the_same_changes() {
    const SIZE: u32 = 20_000;
    let mut numbers = Numbers(1);
    let mut broker = Broker::holding(0..SIZE);
    let mut handed_out = HashSet::new();
    for offset in (0..SIZE).step_by(100) {
        handed_out.extend(broker.page(offset, Some(100)).into_items());
        change_one_in_five(&mut broker, &mut numbers, SIZE, 50);
    }
    let missed = (0..SIZE).filter(|number| number % 5 != 0 && !handed_out.contains(&id(*number))).count();
    assert!(missed > 0);
}

#[test]
fn the_shared_entities_bound_the_deletions_that_cost_no_request() {
    let deleting = |deleted: u32| {
        let (_, offsets) = walk(Broker::holding(0..500), Some(100), |broker, requests| {
            if requests == 1 {
                broker.entities.retain(|&number| number >= deleted);
            }
        });
        offsets
    };
    assert_eq!(deleting(WIDEST - 1)[..3], [0, 80, 160]);
    assert_eq!(deleting(WIDEST)[..3], [0, 80, 60]);
}
