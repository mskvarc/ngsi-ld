//! The success status of a page of a query or of a retrieval (NGSI-LD clauses 4.3.6.8, 5.14.4, 5.14.5 and 6.3.10).

use crate::http::{
    Coverage,
    headers::{ContentRange, OptionalHeader},
};
use http::StatusCode;

/// The success status a page of a query or a retrieval is answered with, as its builder sets it.
///
/// NGSI-LD clauses 4.3.6.8, 5.14.4, 5.14.5 and 6.3.10.
///
/// A [`Page`](crate::http::Page) and a [`Retrieved`](crate::http::Retrieved) read from a response report their status
/// as the [`StatusCode`] the broker answered.
///
/// The enum is `#[non_exhaustive]`: a later version of the specification may answer a query or a retrieval with
/// another success status.
///
/// ```
/// use http::StatusCode;
/// use ngsi_ld::http::{ResultStatus, Retrieved};
///
/// let amended = Retrieved::builder()
///     .body("vehicle")
///     .status(ResultStatus::NonAuthoritativeInformation)
///     .build();
/// assert_eq!(amended.status(), StatusCode::NON_AUTHORITATIVE_INFORMATION);
/// assert!(amended.coverage().is_whole());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ResultStatus {
    /// 200 OK.
    #[default]
    Ok,
    /// 201 Created: the entity map a query or a creation of an entity map created (clauses 5.14.4 and 5.14.5).
    Created,
    /// 203 Non-Authoritative Information: a payload the broker amended to another version (clause 4.3.6.8).
    NonAuthoritativeInformation,
    /// 206 Partial Content: a temporal answer that covers the part of the requested time range its `Content-Range`
    /// names (clause 6.3.10).
    PartialContent(ContentRange),
}

impl ResultStatus {
    /// The status code.
    pub(crate) const fn code(&self) -> StatusCode {
        match self {
            Self::Ok => StatusCode::OK,
            Self::Created => StatusCode::CREATED,
            Self::NonAuthoritativeInformation => StatusCode::NON_AUTHORITATIVE_INFORMATION,
            Self::PartialContent(_) => StatusCode::PARTIAL_CONTENT,
        }
    }

    /// The part of the requested time range an answer with this status covers.
    pub(crate) fn into_coverage(self) -> Coverage {
        match self {
            Self::Ok | Self::Created | Self::NonAuthoritativeInformation => Coverage::Whole,
            Self::PartialContent(range) => Coverage::Partial(OptionalHeader::Valid(range)),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::http::{
        Coverage,
        Page,
        ResultStatus,
        Retrieved,
        headers::{ContentRange, ContentRangeSize, OptionalHeader},
    };
    use http::StatusCode;
    use pretty_assertions::assert_eq;
    use std::num::NonZeroU64;

    /// The part of a time range a partial answer covers: five instances back from its end.
    fn covered() -> ContentRange {
        ContentRange::try_new(
            "2018-08-01T12:07:00Z".parse().unwrap(),
            "2018-08-01T12:03:00Z".parse().unwrap(),
            ContentRangeSize::LastN(NonZeroU64::new(5).unwrap()),
        )
        .unwrap()
    }

    #[test]
    fn a_page_and_a_retrieval_are_built_with_the_code_and_the_coverage_of_each_status() {
        let cases = [
            (ResultStatus::Ok, StatusCode::OK, Coverage::Whole),
            (ResultStatus::Created, StatusCode::CREATED, Coverage::Whole),
            (
                ResultStatus::NonAuthoritativeInformation,
                StatusCode::NON_AUTHORITATIVE_INFORMATION,
                Coverage::Whole,
            ),
            (
                ResultStatus::PartialContent(covered()),
                StatusCode::PARTIAL_CONTENT,
                Coverage::Partial(OptionalHeader::Valid(covered())),
            ),
        ];
        for (status, code, coverage) in cases {
            let page = Page::builder().items(["vehicle"]).status(status.clone()).build();
            assert_eq!((page.status(), page.coverage()), (code, &coverage), "{status:?}");
            let retrieved = Retrieved::builder().body("vehicle").status(status).build();
            assert_eq!((retrieved.status(), retrieved.coverage()), (code, &coverage));
        }
    }

    #[test]
    fn a_page_and_a_retrieval_are_built_with_200_by_default() {
        assert_eq!(ResultStatus::default(), ResultStatus::Ok);
        assert_eq!(Page::builder().items(["vehicle"]).build().status(), StatusCode::OK);
        assert_eq!(Retrieved::builder().body("vehicle").build().status(), StatusCode::OK);
    }
}
