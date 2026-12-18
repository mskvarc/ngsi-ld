//! The scripts a server serves, each answering the requests below the root of its endpoint.

use crate::{
    listener::{Responder, empty_response},
    mock::{Script, ServerError},
};
use bytes::Bytes;
use http::{Request, Response, StatusCode};
use std::{future, sync::Arc};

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
    // A script answers at once, so the future is ready when made.
    fn answer(&self, request: Request<Bytes>) -> impl Future<Output = Response<Bytes>> + Send {
        let response = self
            .below(request.uri().path())
            .map_or_else(|| empty_response(StatusCode::NOT_FOUND), |script| script.respond(&request));
        future::ready(response)
    }
}
