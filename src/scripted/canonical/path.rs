//! The path of a request, below the root of the endpoint a script answers as or of the base URL of remote contexts.

use percent_encoding::percent_decode_str;
use url::Url;

/// The percent-decoded segments of the path of a root: the base URL of an endpoint or of remote contexts, or a prefix
/// below it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::scripted) struct Root(Vec<Vec<u8>>);

impl Root {
    /// The root whose path is the one of `base`.
    pub(in crate::scripted) fn of(base: &Url) -> Root {
        Root::from_segments(segments(base.path()))
    }

    /// The root whose path has `segments`. The path of a root ends in `/`, which is no segment of the paths below it,
    /// so a last segment that is empty is dropped.
    pub(in crate::scripted) fn from_segments(mut segments: Vec<Vec<u8>>) -> Root {
        if segments.last().is_some_and(Vec::is_empty) {
            segments.pop();
        }
        Root(segments)
    }

    /// How many segments the root has: a root below another has more.
    #[cfg(feature = "scripted-server")]
    pub(in crate::scripted) const fn depth(&self) -> usize {
        self.0.len()
    }

    /// Whether the path whose segments are `segments` is below the root, or is the root itself.
    pub(in crate::scripted) fn holds(&self, segments: &[Vec<u8>]) -> bool {
        segments.starts_with(&self.0)
    }

    /// The segments of `path` below the root, whatever host and port the request named; `None` when `path` is not
    /// below the root.
    pub(in crate::scripted) fn below(&self, path: &str) -> Option<Vec<Vec<u8>>> {
        let mut segments = segments(path);
        self.holds(&segments).then(|| segments.split_off(self.0.len()))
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
    use crate::scripted::canonical::path::Root;
    use pretty_assertions::assert_eq;
    use url::Url;

    fn root(base: &str) -> Root {
        Root::of(&Url::parse(base).unwrap())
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
    fn a_root_of_segments_drops_the_empty_last_one_of_a_path_ending_in_a_slash() {
        let prefix = Root::from_segments(segments(&["contexts", ""]));
        assert_eq!(prefix, Root::from_segments(segments(&["contexts"])));
        assert!(prefix.holds(&segments(&["contexts", "vehicle.jsonld"])));
        assert!(prefix.holds(&segments(&["contexts"])));
        assert!(!prefix.holds(&segments(&["contextsx"])));
    }

    #[test]
    fn an_encoded_segment_that_is_not_utf8_compares_as_bytes() {
        assert_eq!(root("http://broker.test/").below("/entities/%FF"), Some(vec![b"entities".to_vec(), vec![0xFF]]));
    }
}
