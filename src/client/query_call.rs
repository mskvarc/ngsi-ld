//! What the builder of a query makes of its arguments: a call that is sent once, or walked page by page.

use crate::{
    client::{Answering, ClientError, Pages, Transport, pages::paged_query::PagedQuery, route::Route},
    http::Page,
    model::{EntityId, Tenant},
};

/// Generates `send()`, the finishing function of a query builder that asks for one page.
///
/// `send_query!(Builder<'_, '_>, builder_state, Item)` adds it to the builder `Builder`, which has the lifetimes given,
/// whose state module is `builder_state`, and whose private `finish()` answers with a [`QueryCall`] for pages of `Item`.
macro_rules! send_query {
    ($builder:ident<$($lifetime:lifetime),+>, $state:ident, $item:ty) => {
        impl<T: $crate::client::Transport, M: $crate::client::Answering, S: $state::State> $builder<$($lifetime),+, T, M, S> {
            /// Sends the request and reads the response.
            ///
            /// # Errors
            ///
            /// Returns [`ClientError`](crate::client::ClientError) when an argument is invalid, the request is refused
            /// before sending, the broker answers with an error, or the transport fails.
            pub async fn send(self) -> Result<M::Answer<$crate::http::Page<$item>>, $crate::client::ClientError<T::Error>>
            where
                S: $state::IsComplete,
            {
                self.finish()?.send().await
            }
        }
    };
}

/// Generates `overlapping_pages()`, the finishing function of a query builder that walks every page.
///
/// `overlapping_pages!(Builder<'c, '_>, builder_state, Item => id)` adds it to the builder `Builder`, as [`send_query!`]
/// does; `'c` is the lifetime of the client and of every reference the query keeps, and `id` borrows the id of an item.
macro_rules! overlapping_pages {
    ($builder:ident<$($lifetime:lifetime),+>, $state:ident, $item:ty => $id:expr) => {
        impl<'c, T: $crate::client::Transport, M: $crate::client::Answering, S: $state::State> $builder<$($lifetime),+, T, M, S> {
            /// Walks over every entity once, on pages that overlap.
            ///
            /// The pages of a query are cut from a result that changes: when an entity is deleted between two requests,
            /// the ones after it move up, and a walk that goes from one page straight to the next skips an entity (NGSI-LD
            /// clause 5.5.9.1). Here every page starts before the end of the last one. A page that holds an entity handed
            /// out before leaves no gap, and one that holds none is asked for again from further back. An entity that
            /// matches the query during the whole walk is handed out once, whatever is created and deleted around it; one
            /// that starts or stops matching meanwhile is handed out once or not at all.
            ///
            /// The walk sets the `ordering`, the `offset` and the `locality` of the query itself, so a builder that has
            /// one of them set, or an `entity_map`, does not have this method: it orders by `id`, the one member that
            /// never changes, and asks the broker for its own data only, as an ordering applies to nothing else (clause
            /// 4.23.1). The broker has to page by `limit` and `offset` (clause 5.5.9.2) and to apply the ordering: one that
            /// accepts an ordering and ignores it may hide entities from the walk.
            ///
            /// `limit` is the size of a page, and at least 2; the larger the pages, the fewer requests. The walk sends
            /// about one request per page, and one more to see that nothing follows the last entity. It keeps the ids of
            /// the entities handed out in memory.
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
            /// use ngsi_ld::{client::Client, model::SimplifiedEntity};
            ///
            /// async fn every_vehicle(client: &Client<Offline>) -> anyhow::Result<Vec<SimplifiedEntity>> {
            ///     let pages = client
            ///         .entities()
            ///         .query_simplified()
            ///         .entity_type("Vehicle")
            ///         .limit(1000)
            ///         .overlapping_pages()?;
            ///     Ok(pages.try_collect().await?)
            /// }
            /// ```
            ///
            /// # Errors
            ///
            /// Returns [`ClientError`](crate::client::ClientError) when an argument is invalid, `limit` is less than 2, the
            /// query has a flat join, or the request is refused for another reason. Nothing is sent yet:
            /// [`Pages::next`](crate::client::Pages::next) sends the requests and reports what fails then.
            pub fn overlapping_pages(self) -> Result<$crate::client::Pages<'c, T, $item, M>, $crate::client::ClientError<T::Error>>
            where
                S: $state::IsComplete,
                S::Ordering: $state::IsUnset,
                S::Offset: $state::IsUnset,
                S::Locality: $state::IsUnset,
                S::EntityMap: $state::IsUnset,
            {
                let locality = self.self_receiver.route.local();
                self.ordering($crate::query::ordering::by("id"))
                    .locality(locality)
                    .finish()?
                    .overlapping_pages($id)
            }
        }
    };
}

/// A query with its arguments built, and where it goes.
#[derive(Debug)]
pub(super) struct QueryCall<'c, 't, T, M, Q> {
    /// The client, and the snapshot the query is aimed at.
    pub(super) route: Route<'c, T, M>,
    /// The tenant the call names; `None` is the client's.
    pub(super) tenant: Option<&'t Tenant>,
    /// The query.
    pub(super) query: Q,
}

impl<T: Transport, M: Answering, Q> QueryCall<'_, '_, T, M, Q> {
    /// Sends the query and answers with the page it asks for.
    pub(super) async fn send<I>(self) -> Result<M::Answer<Page<I>>, ClientError<T::Error>>
    where
        Q: PagedQuery<I>,
    {
        self.route.send_selection(&self.query.operation(), self.tenant).await
    }
}

impl<'c, T: Transport, M: Answering, Q> QueryCall<'c, 'c, T, M, Q> {
    /// The walk over the overlapping pages of the query, whose items `id` names.
    pub(super) fn overlapping_pages<I>(self, id: fn(&I) -> &EntityId) -> Result<Pages<'c, T, I, M>, ClientError<T::Error>>
    where
        Q: PagedQuery<I> + 'c,
    {
        Pages::overlapping(self.route, self.query, id, self.tenant)
    }
}
