//! The scripts a server serves, each answering the requests below the root of its endpoint.

use crate::{
    listener::{Responder, empty_response},
    mock::{Script, ServerError},
};
use bytes::Bytes;
use http::{Request, Response, StatusCode};
use std::sync::Arc;
use tokio::time;

/// The scripts a server serves, the deepest root first, so that a request goes to the script whose root is the longest
/// one its path is below.
#[derive(Debug)]
pub(super) struct Scripts(Vec<Arc<Script>>);

impl Scripts {
    /// The scripts `scripts`.
    ///
    /// # Errors
    ///
    /// Returns [`ServerError::SharedRoot`] when two of them answer below the same root.
    pub(super) fn new(scripts: impl IntoIterator<Item = Arc<Script>>) -> Result<Scripts, ServerError> {
        let mut scripts: Vec<Arc<Script>> = scripts.into_iter().collect();
        scripts.sort_by(|first, second| second.root().depth().cmp(&first.root().depth()).then_with(|| first.root().cmp(second.root())));
        let shared = scripts.windows(2).find_map(|pair| match pair {
            [first, second] if first.root() == second.root() => Some(second),
            _other => None,
        });
        match shared {
            Some(script) => Err(ServerError::SharedRoot {
                // The error names the endpoint it refused, which the script keeps.
                endpoint: script.endpoint().base_url().clone(),
            }),
            None => Ok(Scripts(scripts)),
        }
    }

    /// The script whose root is the longest one `path` is below.
    fn below(&self, path: &str) -> Option<&Script> {
        self.0.iter().find(|script| script.root().below(path).is_some()).map(Arc::as_ref)
    }
}

impl Responder for Scripts {
    /// Answers `request` with the script below whose root it is, once the delay of its answer has passed, or with 404
    /// Not Found when it is below no root.
    async fn answer(&self, request: Request<Bytes>) -> Response<Bytes> {
        let Some(script) = self.below(request.uri().path()) else {
            return empty_response(StatusCode::NOT_FOUND);
        };
        let (response, delay) = script.answer(&request);
        if !delay.is_zero() {
            time::sleep(delay).await;
        }
        response
    }
}
