//! A script or remote contexts as a transport: a client sends through them and reads their answers, without a socket.

use crate::{
    client::Transport,
    scripted::{RemoteContexts, Script},
};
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

impl Transport for RemoteContexts {
    type Error = Infallible;

    // Remote contexts answer at once, so their future is ready when made.
    fn send(&self, request: Request<Bytes>) -> impl Future<Output = Result<Response<Bytes>, Infallible>> + Send {
        future::ready(Ok(self.respond(&request)))
    }
}
