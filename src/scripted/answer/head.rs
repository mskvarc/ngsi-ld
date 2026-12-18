//! The answer of a HEAD request (ETSI TS 104 176 clause 5): 204 with the head of the answer of the GET and no body.

use crate::{
    http::{
        ResponseHead,
        operation::{Head, HeadOperation},
    },
    scripted::{
        Answerable,
        answer::encoded::{EncodedAnswer, Unencodable},
    },
    seal::Seal,
};
use http::StatusCode;

impl<O: HeadOperation> Answerable for Head<'_, O> {
    // The extensions of the head are what a transport attached to a response it received, which no response sent
    // carries.
    fn encode_outcome(&self, _: Seal, head: &ResponseHead) -> Result<EncodedAnswer, Unencodable> {
        Ok(EncodedAnswer::empty(StatusCode::NO_CONTENT)
            .with_version(head.version())
            // The answer owns its headers, and the outcome keeps its own.
            .with_headers(head.headers().clone()))
    }
}
