//! A receiver: a subscription to topics of an MQTT server, through a transport, whose messages it reads as one kind of
//! notification.

#[cfg(feature = "linked-data")]
use crate::linked_data::ActiveContext;
use crate::{
    http::respelling::ReadingContext,
    model::{DocumentError, Entity, Lossless, MemberError, Output, Projected, SimplifiedEntity},
    mqtt::{Notifications, ReceiveError, Serving, SubscribeError, TopicFilter, Transport, courier::relay, notifications::queue},
    registration::CSourceNotification,
    subscription::{MqttQos, Notification},
};
use jstrict::Value as Json;
#[cfg(feature = "linked-data")]
use std::sync::Arc;

/// A notification of entities in the normalized or concise representation.
type EntityNotification = Notification<Vec<Entity<Output>>>;

/// A notification of entities in the simplified representation.
type SimplifiedNotification = Notification<Vec<SimplifiedEntity>>;

/// A notification of entities in the normalized or concise representation that a projection may have reduced.
type ProjectedNotification = Notification<Vec<Entity<Output, Projected>>>;

/// A notification of entities in the simplified representation that a projection may have reduced.
type ProjectedSimplifiedNotification = Notification<Vec<SimplifiedEntity<Projected>>>;

/// A subscription to topics of an MQTT server that a broker publishes notifications to (NGSI-LD clause 7).
///
/// [`Receiver::new`] takes the [`Transport`], the MQTT client, and [`Receiver::subscribe`] subscribes to the topic of
/// the subscription's MQTT endpoint, or to a filter matching it, once the server acknowledged it, so that no
/// notification published afterwards is missed. A method then reads each message as one kind of notification the crate
/// reads, and returns the [`Serving`] future, which drives the transport, with the [`Notifications`] it fills. The
/// kind follows from the subscription, which says the representation (`format`) and the projection (`pick`, `omit`) of
/// the entities it notifies (clauses 5.2.14 and 5.3.1):
///
/// - [`Receiver::entities`] and [`Receiver::simplified`] read the entities of a subscription in the normalized or
///   concise representation, or in the simplified one;
/// - [`Receiver::projected`] and [`Receiver::projected_simplified`] read them when a `pick` or `omit` may remove their
///   `id` or `type`;
/// - [`Receiver::registrations`] reads the notifications of a subscription to context source registrations (clause
///   5.3.2).
///
/// The payload of each message is an MQTT notification message (clause 7.2), whose body is the notification and whose
/// metadata the [`Delivered`](crate::mqtt::Delivered) notification keeps. A message that is not one, or whose body is
/// not a notification of the kind the receiver reads, is queued as its [`ReceiveError`], and the receiver goes on with
/// the next.
///
/// A notification is read in the spelling of the core `@context`. With the `linked-data` feature,
/// `Receiver::active_context` reads it under the active context of the `@context` the subscription names for its
/// notifications (its `jsonldContext`, clause 5.2.15), which the broker compacts them against.
///
/// ```
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() -> anyhow::Result<()> {
/// use ngsi_ld::{
///     model::Lossless,
///     mqtt::{Message, Receiver, TopicFilter, TopicName, Transport},
///     subscription::MqttQos,
/// };
/// use std::{collections::VecDeque, convert::Infallible, future};
///
/// /// Grants every subscription, delivers the messages it holds, then waits for ever, for tests.
/// struct Replay(VecDeque<Message>);
///
/// impl Transport for Replay {
///     type Error = Infallible;
///
///     async fn subscribe(
///         &mut self,
///         _: &TopicFilter,
///         qos: MqttQos,
///     ) -> Result<Option<MqttQos>, Infallible> {
///         Ok(Some(qos))
///     }
///
///     async fn receive(&mut self) -> Result<Message, Infallible> {
///         match self.0.pop_front() {
///             Some(message) => Ok(message),
///             None => future::pending().await,
///         }
///     }
/// }
///
/// let payload = concat!(
///     r#"{"metadata":{"Content-Type":"application/ld+json"},"body":{"#,
///     r#""id":"urn:ngsi-ld:Notification:1","type":"Notification","#,
///     r#""subscriptionId":"urn:ngsi-ld:Subscription:fleet","notifiedAt":"2024-05-01T10:00:00Z","#,
///     r#""data":[{"id":"urn:ngsi-ld:Vehicle:A4567","type":"Vehicle"}]}}"#
/// );
/// let topic: TopicName = "fleet/vehicles".parse()?;
/// let message = Message::builder(topic, payload)
///     .qos(MqttQos::AtLeastOnce)
///     .build();
///
/// let mut receiver = Receiver::new(Replay(VecDeque::from([message])));
/// let granted = receiver
///     .subscribe(&"fleet/#".parse::<TopicFilter>()?, MqttQos::ExactlyOnce)
///     .await?;
/// assert_eq!(granted, MqttQos::ExactlyOnce);
/// let (serving, mut notifications) = receiver.entities(Lossless::Normalized);
/// let serving = tokio::spawn(serving);
///
/// if let Some(delivered) = notifications.next().await {
///     let delivered = delivered?;
///     assert_eq!(delivered.message().topic().to_string(), "fleet/vehicles");
///     assert_eq!(delivered.notification().data().len(), 1);
/// }
/// drop(notifications);
/// serving.await??;
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
pub struct Receiver<T> {
    /// The MQTT client.
    transport: T,
    /// How the notifications are read.
    reading: ReadingContext,
}

impl<T: Transport> Receiver<T> {
    /// The receiver of the messages `transport` receives, subscribed to no topic yet.
    pub fn new(transport: T) -> Receiver<T> {
        Receiver {
            transport,
            reading: ReadingContext::default(),
        }
    }

    /// Subscribes to `filter`, asking for its messages at `qos` at most, and returns once the server acknowledged the
    /// subscription, with the quality of service it granted, which may be lower than `qos`.
    ///
    /// The messages a broker publishes reach the receiver at the lower of the quality of service it publishes with,
    /// the `MQTT-QoS` of the subscription's endpoint (clause 7.2), and the one granted here, so `ExactlyOnce` receives
    /// each at the quality it was published with.
    ///
    /// The transport is driven only while a subscription or the serving future runs. A server closes a connection that
    /// sends nothing for one and a half times its keep-alive (MQTT section 3.1.2.10), so the serving future runs soon
    /// after the last subscription.
    ///
    /// # Errors
    ///
    /// Returns [`SubscribeError::Transport`] when the transport could not subscribe, and [`SubscribeError::Refused`]
    /// when the server refused the subscription.
    pub async fn subscribe(&mut self, filter: &TopicFilter, qos: MqttQos) -> Result<MqttQos, SubscribeError<T::Error>> {
        self.transport
            .subscribe(filter, qos)
            .await
            .map_err(SubscribeError::Transport)?
            .ok_or_else(|| SubscribeError::Refused { filter: filter.clone() })
    }

    /// Reads every notification under `active`: the active context of the `@context` the subscription names for its
    /// notifications, which the broker compacts them against (clauses 5.2.15 and 5.5.7). Every member and value is read
    /// through it, keyword aliases, other terms for the IRIs of core terms, a default language or base direction and
    /// type and container mappings included (see [`ActiveContext::core_spelling`]).
    #[cfg(feature = "linked-data")]
    #[must_use]
    pub fn active_context(mut self, active: ActiveContext) -> Receiver<T> {
        self.reading = ReadingContext::new(Arc::new(active));
        self
    }
}

impl<T: Transport + 'static> Receiver<T> {
    /// Reads the notifications of a subscription to entities in the normalized or concise representation `form`, the
    /// subscription's `notification.format` (clause 5.2.14), and returns the future serving the transport with the
    /// notifications it fills.
    pub fn entities(self, form: Lossless) -> (Serving<T::Error>, Notifications<EntityNotification>) {
        self.reading(move |json| EntityNotification::from_json(json, form), ReceiveError::Notification)
    }

    /// Reads the notifications of a subscription to entities in the simplified representation, the subscription's
    /// `notification.format` `keyValues` (clauses 4.5.4 and 5.2.14), and returns the future serving the transport with
    /// the notifications it fills.
    pub fn simplified(self) -> (Serving<T::Error>, Notifications<SimplifiedNotification>) {
        self.reading(SimplifiedNotification::from_json, ReceiveError::Notification)
    }

    /// Reads the notifications of a subscription to entities in the normalized or concise representation `form` whose
    /// `pick` or `omit` may remove the `id` or the `type` of an entity (NGSI-LD Table 6.4.3.2-1), and returns the
    /// future serving the transport with the notifications it fills.
    pub fn projected(self, form: Lossless) -> (Serving<T::Error>, Notifications<ProjectedNotification>) {
        self.reading(move |json| ProjectedNotification::from_json(json, form), ReceiveError::Notification)
    }

    /// Reads the notifications of a subscription to entities in the simplified representation whose `pick` or `omit`
    /// may remove the `id` or the `type` of an entity (NGSI-LD Table 6.4.3.2-1), and returns the future serving the
    /// transport with the notifications it fills.
    pub fn projected_simplified(self) -> (Serving<T::Error>, Notifications<ProjectedSimplifiedNotification>) {
        self.reading(ProjectedSimplifiedNotification::from_json, ReceiveError::Notification)
    }

    /// Reads the context source notifications of a subscription to context source registrations (clause 5.3.2), and
    /// returns the future serving the transport with the notifications it fills.
    pub fn registrations(self) -> (Serving<T::Error>, Notifications<CSourceNotification>) {
        self.reading(CSourceNotification::from_json, ReceiveError::CSourceNotification)
    }

    /// Reads each notification with `read`, in the spelling the receiver reads notifications in, an error being the
    /// `ReceiveError` `error` makes of it, and returns the future serving the transport with the notifications it
    /// fills.
    fn reading<N, K, F>(self, read: F, error: fn(DocumentError<K>) -> ReceiveError) -> (Serving<T::Error>, Notifications<N>)
    where
        N: Send + 'static,
        K: From<MemberError> + 'static,
        F: Fn(Json) -> Result<N, DocumentError<K>> + Send + Sync + 'static,
    {
        let Receiver { transport, reading } = self;
        let parse = move |text: &str| reading.read(text, &read).map_err(error);
        let (sender, notifications) = queue();
        (Serving::new(relay(transport, parse, sender)), notifications)
    }
}
