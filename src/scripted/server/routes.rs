//! The scripts and remote contexts a server serves, each answering the requests below its root.

use crate::{
    listener::{Responder, empty_response},
    scripted::{Served, ServerError},
};
use bytes::Bytes;
use http::{Request, Response, StatusCode};
use tokio::time;

/// The scripts and remote contexts a server serves, the deepest root first, so that a request goes to the one whose
/// root is the longest its path is below.
#[derive(Debug)]
pub(super) struct Routes(Vec<Served>);

impl Routes {
    /// The routes to `served`.
    ///
    /// # Errors
    ///
    /// Returns [`ServerError::SharedRoot`] when two of them answer below the same root.
    pub(super) fn new(served: impl IntoIterator<Item = Served>) -> Result<Routes, ServerError> {
        let mut served: Vec<Served> = served.into_iter().collect();
        served.sort_by(|first, second| second.root().depth().cmp(&first.root().depth()).then_with(|| first.root().cmp(second.root())));
        let shared = served.windows(2).find_map(|pair| match pair {
            [first, second] if first.root() == second.root() => Some(second),
            _other => None,
        });
        match shared {
            Some(served) => Err(ServerError::SharedRoot {
                // The error names the base URL it refused, which the script or the remote contexts keep.
                base_url: served.base_url().clone(),
            }),
            None => Ok(Routes(served)),
        }
    }

    /// What answers below the longest root `path` is below.
    fn below(&self, path: &str) -> Option<&Served> {
        self.0.iter().find(|served| served.root().below(path).is_some())
    }
}

impl Responder for Routes {
    /// Answers `request` with the script or the remote contexts below whose root it is, once the delay of the answer
    /// has passed, or with 404 Not Found when it is below no root.
    async fn answer(&self, request: Request<Bytes>) -> Response<Bytes> {
        let Some(served) = self.below(request.uri().path()) else {
            return empty_response(StatusCode::NOT_FOUND);
        };
        let (response, delay) = served.answer(&request);
        if !delay.is_zero() {
            time::sleep(delay).await;
        }
        response
    }
}
