//! The path of a request, below the root of the endpoint a script answers as.

use crate::http::Endpoint;
use percent_encoding::percent_decode_str;

/// The percent-decoded segments of the path of the root of an endpoint.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::mock) struct Root(Vec<Vec<u8>>);

impl Root {
    /// The root of `endpoint`. The path of a root ends in `/`, which is no segment of the paths below it.
    pub(in crate::mock) fn of(endpoint: &Endpoint) -> Root {
        let mut segments = segments(endpoint.base_url().path());
        if segments.last().is_some_and(Vec::is_empty) {
            segments.pop();
        }
        Root(segments)
    }

    /// How many segments the root has: a root below another has more.
    #[cfg(feature = "mock-server")]
    pub(in crate::mock) const fn depth(&self) -> usize {
        self.0.len()
    }

    /// The segments of `path` below the root, whatever host and port the request named; `None` when `path` is not
    /// below the root.
    pub(in crate::mock) fn below(&self, path: &str) -> Option<Vec<Vec<u8>>> {
        let mut segments = segments(path);
        segments.starts_with(&self.0).then(|| segments.split_off(self.0.len()))
    }
}

/// The percent-decoded segments of `path` (RFC 3986 sections 2.1 and 3.3), as bytes, so a segment that does not
/// decode to UTF-8 still compares exactly.
fn segments(path: &str) -> Vec<Vec<u8>> {
    path.strip_prefix('/')
        .unwrap_or(path)
        .split('/')
        .map(|segment| percent_decode_str(segment).collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::{http::Endpoint, mock::canonical::path::Root};
    use pretty_assertions::assert_eq;
    use url::Url;

    fn root(base: &str) -> Root {
        Root::of(&Endpoint::builder().base_url(Url::parse(base).unwrap()).build().unwrap())
    }

    fn segments(names: &[&str]) -> Vec<Vec<u8>> {
        names.iter().map(|name| name.as_bytes().to_vec()).collect()
    }

    #[test]
    fn a_path_below_the_root_gives_its_decoded_segments() {
        let root = root("http://broker.test/ngsi-ld/v1/");
        assert_eq!(
            root.below("/ngsi-ld/v1/entities/urn%3Angsi-ld%3AVehicle%3AA4567"),
            Some(segments(&["entities", "urn:ngsi-ld:Vehicle:A4567"]))
        );
        assert_eq!(
            root.below("/ngsi-ld/v1/entities/urn:ngsi-ld:Vehicle:A4567"),
            Some(segments(&["entities", "urn:ngsi-ld:Vehicle:A4567"]))
        );
    }

    #[test]
    fn a_path_outside_the_root_gives_nothing() {
        assert_eq!(root("http://broker.test/ngsi-ld/v1/").below("/other/v1/entities"), None);
        assert_eq!(root("http://broker.test/ngsi-ld/v1/").below("/ngsi-ld"), None);
    }

    #[test]
    fn below_the_root_of_a_host_is_the_whole_path() {
        assert_eq!(root("http://broker.test/").below("/entities"), Some(segments(&["entities"])));
    }

    #[test]
    fn an_encoded_segment_that_is_not_utf8_compares_as_bytes() {
        assert_eq!(root("http://broker.test/").below("/entities/%FF"), Some(vec![b"entities".to_vec(), vec![0xFF]]));
    }
}
