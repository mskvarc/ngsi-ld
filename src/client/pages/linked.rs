//! Walking the pages of a query through the `next` link of each (NGSI-LD clause 6.3.10).

use crate::{
    client::{Answering, ClientError, Transport, route::Route},
    http::{
        Page,
        headers::NgsiLdEntityMap,
        operation::{Operation, PageRequest},
    },
    model::Tenant,
    snapshot::SnapshotId,
};
use url::Url;

/// Where a walk through the links stands; `A` is the answer that holds the first page.
#[derive(Debug)]
pub(super) struct LinkedPages<A> {
    /// The first page, already received, until it is handed out; boxed, as a page is much larger than a link.
    first: Option<Box<A>>,
    /// The page to request next; `None` before the first page is handed out and after the last one.
    following: Option<Box<FollowingPage>>,
}

/// The page to request next, on the tenant and snapshot and with the entity map of the query.
#[derive(Debug)]
struct FollowingPage {
    /// The `next` link of the page handed out last.
    url: Url,
    /// The tenant of the query; `None` is the default tenant.
    tenant: Option<Tenant>,
    /// The snapshot the query was aimed at.
    snapshot: Option<SnapshotId>,
    /// The entity map of the query, if it uses one (clause 4.3.6.7).
    entity_map: Option<NgsiLdEntityMap>,
}

impl FollowingPage {
    /// The page `page` links as the next one.
    fn after<I>(page: &Page<I>) -> Option<Box<FollowingPage>> {
        // The page goes to the caller, so the walk keeps its own copy of the link, the tenant, the snapshot and the
        // map.
        page.next().map(|url| {
            Box::new(FollowingPage {
                url: url.clone(),
                tenant: page.tenant().cloned(),
                snapshot: page.snapshot().cloned(),
                entity_map: page.following_entity_map().cloned(),
            })
        })
    }

    /// The request for the page.
    const fn request<I>(&self) -> PageRequest<'_, I> {
        PageRequest::new(&self.url, self.tenant.as_ref(), self.snapshot.as_ref(), self.entity_map.as_ref())
    }
}

impl<A> LinkedPages<A> {
    /// The walk that starts with `first`.
    pub(super) fn new(first: A) -> LinkedPages<A> {
        LinkedPages {
            first: Some(Box::new(first)),
            following: None,
        }
    }

    /// The following page, requested through `route`; `None` when no page is left.
    ///
    /// The walk moves on once the page is read, so a page whose request failed or was dropped is still the following
    /// one.
    pub(super) async fn next<T, I, M>(&mut self, route: &Route<'_, T, M>) -> Option<Result<A, ClientError<T::Error>>>
    where
        T: Transport,
        I: Send,
        M: Answering<Answer<Page<I>> = A>,
        for<'a> PageRequest<'a, I>: Operation<Outcome = Page<I>> + Sync,
    {
        let answer = match (self.first.take(), &self.following) {
            (Some(first), _) => *first,
            (None, Some(following)) => match route.send(&following.request(), None).await {
                Ok(answer) => answer,
                Err(error) => return Some(Err(error)),
            },
            (None, None) => return None,
        };
        self.following = FollowingPage::after(M::outcome(&answer));
        Some(Ok(answer))
    }
}
