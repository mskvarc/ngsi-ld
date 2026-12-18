//! What drives the transport of a receiver: it receives each message, reads it as a notification and queues what it
//! read.

use crate::{
    mqtt::{Delivered, Message, ReceiveError, Transport, notifications::Received},
    subscription::MqttNotification,
};
use std::{future, pin::pin, str, task::Poll};
use tokio::sync::mpsc::Sender;

/// Receives each message `transport` delivers, reads its body with `parse` as a notification of the kind `N`, and
/// queues what it read with `sender`, until nobody takes the notifications any more.
///
/// # Errors
///
/// Returns the error of the transport when it could not receive a message.
pub(super) async fn relay<T, N, F>(mut transport: T, parse: F, sender: Sender<Received<N>>) -> Result<(), T::Error>
where
    T: Transport,
    F: Fn(&str) -> Result<N, ReceiveError>,
{
    loop {
        let received = {
            let mut receiving = pin!(transport.receive());
            let mut closed = pin!(sender.closed());
            future::poll_fn(|context| {
                if closed.as_mut().poll(context).is_ready() {
                    return Poll::Ready(None);
                }
                receiving.as_mut().poll(context).map(Some)
            })
            .await
        };
        let Some(message) = received else {
            return Ok(());
        };
        if sender.send(read(message?, &parse)).await.is_err() {
            return Ok(());
        }
    }
}

/// Reads `message` as an MQTT notification message (NGSI-LD clause 7.2) whose body `parse` reads as a notification of
/// the kind `N`.
fn read<N>(message: Message, parse: impl Fn(&str) -> Result<N, ReceiveError>) -> Received<N> {
    let text = str::from_utf8(message.payload()).map_err(ReceiveError::Payload)?;
    let envelope = MqttNotification::parse(text).map_err(ReceiveError::Envelope)?;
    let notification = parse(envelope.body())?;
    Ok(Delivered::new(message, envelope, notification))
}
