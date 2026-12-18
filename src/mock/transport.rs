//! A script as a transport: a client sends through it and reads its answers, without a socket.

use crate::{client::Transport, mock::Script};
use bytes::Bytes;
use http::{Request, Response};
use std::{convert::Infallible, future};

impl Transport for Script {
    type Error = Infallible;

    // A script answers at once, so its future is ready when made.
    fn send(&self, request: Request<Bytes>) -> impl Future<Output = Result<Response<Bytes>, Infallible>> + Send {
        future::ready(Ok(self.respond(&request)))
    }
}
