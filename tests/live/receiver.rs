//! A receiver of notifications in the test process, which the broker reaches from its container (clause 6.3.8).

use ngsi_ld::receiver::{Delivered, Listener, ListenerError, Notifications};
use std::{
    env,
    fmt::Debug,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    time::Duration,
};
use tokio::time::{Instant, timeout_at};
use url::Url;

/// The environment variable naming the host under which the broker reaches the test process.
const NOTIFICATION_HOST_VARIABLE: &str = "NGSI_LD_TEST_NOTIFICATION_HOST";

/// Every interface, on a port the system chooses, so the broker reaches the receiver from its container.
const EVERY_INTERFACE: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0);

/// How long a test waits for the notification it expects.
const PATIENCE: Duration = Duration::from_secs(30);

/// A listener serving on a task of its own, and the notifications of kind `N` it received.
pub(crate) struct Receiver<N> {
    /// The notification endpoint URI under which the broker reaches the listener.
    uri: Url,
    /// The notifications the listener received; dropping them stops the listener.
    notifications: Notifications<N>,
}

/// Opens a listener with `open` on every interface and serves it on a task of its own.
pub(crate) async fn receiver<N, F>(open: impl FnOnce(SocketAddr) -> F) -> Receiver<N>
where
    N: Send + 'static,
    F: Future<Output = Result<(Listener, Notifications<N>), ListenerError>>,
{
    let host = env::var(NOTIFICATION_HOST_VARIABLE).expect("NGSI_LD_TEST_NOTIFICATION_HOST names the host under which the broker reaches the tests");
    let (listener, notifications) = open(EVERY_INTERFACE).await.unwrap();
    let mut uri = listener.url().clone();
    uri.set_host(Some(&host)).unwrap();
    tokio::spawn(async move { listener.serve().await.unwrap() });
    Receiver { uri, notifications }
}

impl<N: Debug + Send> Receiver<N> {
    /// The notification endpoint URI under which the broker reaches the receiver.
    pub(crate) fn uri(&self) -> &str {
        self.uri.as_str()
    }

    /// Waits up to 30 seconds for a notification `accept` takes, and returns it with the request that carried it; or,
    /// when none arrives, every other notification and refused request the receiver got.
    pub(crate) async fn notification(&mut self, accept: impl Fn(&N) -> bool) -> Result<Delivered<N>, Vec<String>> {
        let deadline = Instant::now() + PATIENCE;
        let mut others = Vec::new();
        loop {
            match timeout_at(deadline, self.notifications.next()).await {
                Ok(Some(Ok(delivered))) if accept(delivered.notification()) => return Ok(delivered),
                Ok(Some(Ok(delivered))) => others.push(format!("{:?}", delivered.notification())),
                Ok(Some(Err(error))) => others.push(format!("{error:?}")),
                Ok(None) | Err(_) => return Err(others),
            }
        }
    }
}
