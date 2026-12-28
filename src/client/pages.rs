//! Walking every page of a query (NGSI-LD clause 6.3.10).

use crate::{
    client::{
        Answering,
        ClientError,
        OutcomeOnly,
        Transport,
        pages::{linked::LinkedPages, overlapping::OverlappingPages, paged_query::PagedQuery},
        route::Route,
    },
    http::{
        Page,
        operation::{Operation, PageRequest},
    },
    model::{EntityId, Tenant},
    seal::Seal,
};

mod linked;
mod overlap;
mod overlapping;
pub(super) mod paged_query;

/// How a walk finds the following page; `A` is the answer that holds the first page of a walk through the links.
#[derive(Debug)]
enum Way<'c, I, A> {
    /// Through the `next` link of the page before.
    Linked(LinkedPages<A>),
    /// By the offset, starting before the end of the page before; boxed, as it is much larger than the links.
    Overlapping(Box<OverlappingPages<'c, I>>),
}

/// Whether a walk asks for the following page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progress {
    /// It asks.
    Walking,
    /// It stands at a page that could not be read.
    Stopped,
}

/// Every page of a query.
///
/// There are two ways through the pages of a query, each a walk of this type:
///
/// - [`Client::pages`](crate::client::Client::pages) goes from the first page, as `send()` returned it, through the
///   `next` link of each page until a page has none (NGSI-LD clause 6.3.10). Each page is requested on the tenant and
///   snapshot and with the entity map of the query (clauses 4.3.6.7 and 6.3.22). It takes the fewest requests, and
///   suits a result that does not change meanwhile.
/// - `overlapping_pages()`, on the builder of a query of entities or of their temporal evolution
///   ([`overlapping_pages`]), asks for the pages in the order of the entity ids, each starting before the end of the
///   last one. It hands out every entity once, also when others are created and deleted meanwhile.
///
/// A failed request stops the walk: [`next`](Self::next) returns that error once and `None` afterwards, until
/// [`resume`](Self::resume) lets it ask for the same page again. The pages handed out are the caller's, so nothing read
/// before is lost.
///
/// A client from [`Client::with_heads`] walks the pages in [`Answered`](crate::client::Answered) form:
/// every page comes with the status and head of its response. A client from [`Client::with_responses`] walks them in
/// [`Received`](crate::client::Received) form, every page with the body of its response as well.
///
/// ```
/// # use bytes::Bytes;
/// # use http::{Request, Response};
/// # use ngsi_ld::client::Transport;
/// # use std::convert::Infallible;
/// # struct Offline;
/// # impl Transport for Offline {
/// #     type Error = Infallible;
/// #     async fn send(&self, _: Request<Bytes>) -> Result<Response<Bytes>, Infallible> {
/// #         Ok(Response::new(Bytes::from_static(b"[]")))
/// #     }
/// # }
/// use ngsi_ld::client::{Client, ClientError};
///
/// async fn export(client: &Client<Offline>) -> anyhow::Result<()> {
///     let mut pages = client
///         .entities()
///         .query_simplified()
///         .entity_type("Vehicle")
///         .limit(1000)
///         .overlapping_pages()?;
///     let mut attempts = 3;
///     while let Some(page) = pages.next().await {
///         match page {
///             Ok(page) => {
///                 for vehicle in page.items() {
///                     println!("{}", vehicle.id);
///                 }
///             }
///             Err(ClientError::Transport(_)) if attempts > 0 => {
///                 attempts -= 1;
///                 pages.resume();
///             }
///             Err(error) => return Err(error.into()),
///         }
///     }
///     Ok(())
/// }
/// ```
///
/// [`overlapping_pages`]: crate::client::builders::EntitiesQueryBuilder::overlapping_pages
/// [`Client::with_heads`]: crate::client::Client::with_heads
/// [`Client::with_responses`]: crate::client::Client::with_responses
#[derive(Debug)]
pub struct Pages<'c, T, I, M: Answering = OutcomeOnly> {
    /// The client the pages are requested through, and the snapshot a walk by offset is aimed at.
    route: Route<'c, T, M>,
    /// How the walk goes on, and where it stands.
    way: Way<'c, I, M::Answer<Page<I>>>,
    /// Whether the walk goes on.
    progress: Progress,
}

impl<'c, T, I, M: Answering> Pages<'c, T, I, M> {
    /// The walk through the links that starts with `first`.
    pub(crate) fn linked(route: Route<'c, T, M>, first: M::Answer<Page<I>>) -> Pages<'c, T, I, M> {
        Pages {
            route,
            way: Way::Linked(LinkedPages::new(first)),
            progress: Progress::Walking,
        }
    }

    /// Lets a walk that stopped at a page it could not read ask for that page again.
    ///
    /// The following call of [`next`](Self::next) sends the request. When to do so, how often, and after which errors is
    /// the caller's to decide: a transport may fail for a moment, a broker may answer 503, and a request the broker
    /// refuses is refused again. A walk that did not stop goes on as before.
    pub const fn resume(&mut self) {
        self.progress = Progress::Walking;
    }
}

impl<'c, T: Transport, I, M: Answering> Pages<'c, T, I, M> {
    /// The walk over the overlapping pages of `query` on `tenant`, whose items `id` names.
    pub(super) fn overlapping(
        route: Route<'c, T, M>,
        query: impl PagedQuery<I> + 'c,
        id: fn(&I) -> &EntityId,
        tenant: Option<&'c Tenant>,
    ) -> Result<Pages<'c, T, I, M>, ClientError<T::Error>> {
        // Every page is asked for with the same arguments, so what is wrong with them is known before the first one.
        route.check_selection(&*query.operation_at(0), tenant)?;
        let pages = OverlappingPages::try_new(query, id, tenant).map_err(|error| ClientError::Request(error.into()))?;
        Ok(Pages {
            route,
            way: Way::Overlapping(Box::new(pages)),
            progress: Progress::Walking,
        })
    }
}

impl<T: Transport, I: Send, M: Answering> Pages<'_, T, I, M>
where
    for<'a> PageRequest<'a, I>: Operation<Outcome = Page<I>> + Sync,
{
    /// The following page; `None` when no page is left, or when the walk stopped at an error.
    ///
    /// A walk through the links hands out the first page as received, then sends one request per page. A walk over
    /// overlapping pages sends as many requests as it takes to bring an entity no page before it held, and leaves out of
    /// a page the entities handed out before; its total, its links and the head and body of its response are those the
    /// broker answered.
    ///
    /// The walk moves on once a page is read: when the returned future is dropped before, the next call asks for the
    /// same page.
    ///
    /// # Errors
    ///
    /// Yields [`ClientError`] when a page cannot be requested or read, and [`ClientError::NoOverlap`] when the pages of
    /// a walk over overlapping ones do not overlap; the walk stops there, until it is [resumed](Self::resume).
    pub async fn next(&mut self) -> Option<Result<M::Answer<Page<I>>, ClientError<T::Error>>> {
        match self.progress {
            Progress::Walking => {}
            Progress::Stopped => return None,
        }
        let page = match &mut self.way {
            Way::Linked(pages) => pages.next(&self.route).await,
            Way::Overlapping(pages) => pages.next(&self.route).await,
        };
        if let Some(Err(_)) = &page {
            self.progress = Progress::Stopped;
        }
        page
    }

    /// The items of every page, in order.
    ///
    /// # Errors
    ///
    /// Returns the first [`ClientError`] met; the items read before it are dropped.
    pub async fn try_collect(mut self) -> Result<Vec<I>, ClientError<T::Error>> {
        let mut items = Vec::new();
        while let Some(page) = self.next().await {
            items.extend(M::split(Seal::new(), page?).0.into_items());
        }
        Ok(items)
    }
}
