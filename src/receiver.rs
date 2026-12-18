//! A receiver of notifications: a socket that a broker sends notifications to over HTTP (NGSI-LD clause 6.3.8), and
//! the notifications it read, in the order it received them.
//!
//! A [`Listener`] is opened for one kind of notification and returns the [`Notifications`] it fills. Its
//! [`url`](Listener::url) is the `uri` of the notification endpoint of a subscription or a snapshot (clause 5.2.15),
//! and [`Listener::serve`] serves the socket until the notifications are dropped. Each item the notifications yield is
//! a [`Delivered`] notification, which keeps the tenant, the `@context` and the `receiverInfo` headers of the request
//! that carried it, or the [`ReceiveError`] of a request the listener could not read.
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
//! let (listener, mut notifications) =
//!     Listener::entities(SocketAddr::from(([127, 0, 0, 1], 0)), Lossless::Normalized).await?;
//! println!("subscribe with the endpoint {}", listener.url());
//! let serving = tokio::spawn(listener.serve());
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
//! [`Listener`], [`Notifications`], [`Delivered`].
//!
//! # Errors
//!
//! [`ReceiveError`], [`ListenerError`].

pub use crate::receiver::{
    delivered::Delivered,
    error::{ListenerError, ReceiveError},
    listener::Listener,
    notifications::Notifications,
};

mod courier;
mod delivered;
mod error;
mod listener;
mod notifications;
