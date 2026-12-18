//! A receiver of notifications: a socket that a broker sends notifications to over HTTP (NGSI-LD clause 6.3.8), and
//! the notifications it read, in the order it received them.
//!
//! A [`Listener`] is bound to an address, or takes over a socket already bound. Its [`url`](Listener::url) is the
//! `uri` of the notification endpoint of a subscription or a snapshot (clause 5.2.15). It reads one kind of
//! notification, and returns the future serving the socket, until the notifications are dropped, with the
//! [`Notifications`] it fills. Each item the notifications yield is a [`Delivered`] notification, which keeps the URI,
//! the tenant, the `@context` and the header fields of the request that carried it, or the [`ReceiveError`] of a
//! request the listener could not read.
//!
//! A receiver that runs its own HTTP server reads each request with
//! [`NotificationDelivery`](crate::http::NotificationDelivery) instead.
//!
//! ```
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() -> anyhow::Result<()> {
//! use ngsi_ld::{model::Lossless, receiver::Listener};
//! use std::{net::SocketAddr, time::Duration};
//! use tokio::time;
//!
//! let listener = Listener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))?;
//! println!("subscribe with the endpoint {}", listener.url());
//! let (serving, mut notifications) = listener.entities(Lossless::Normalized);
//! let serving = tokio::spawn(serving);
//!
//! // No subscription names the listener here, so no notification arrives.
//! if let Ok(Some(delivered)) =
//!     time::timeout(Duration::from_millis(10), notifications.next()).await
//! {
//!     let delivered = delivered?;
//!     println!("{} entities", delivered.notification().data().len());
//! }
//! drop(notifications);
//! serving.await??;
//! # Ok(())
//! # }
//! ```
//!
//! # Listening
//!
//! [`Listener`], [`Reply`], [`Serving`], [`Notifications`], [`Delivered`].
//!
//! # Errors
//!
//! [`ReceiveError`], [`ListenerError`].

pub use crate::receiver::{
    delivered::Delivered,
    error::{ListenerError, ReceiveError},
    listener::Listener,
    notifications::Notifications,
    reply::Reply,
    serving::Serving,
};

mod courier;
mod delivered;
mod error;
mod listener;
mod notifications;
mod reply;
mod serving;
