//! The instances a client's Retrieve Temporal Evolution asks for (NGSI-LD clause 4.11, Table 6.19.3.1-1).

use crate::{
    client::{ClientError, arguments::build},
    http::operation::TemporalSelection,
    query::temporal_query::{
        DefaultRange,
        TemporalQuery,
        builders::{DefaultRangeBuilder, TemporalQueryBuilder},
    },
};

/// The instances of each attribute a client's Retrieve Temporal Evolution asks for: those a temporal query selects,
/// or those of the broker's default range.
///
/// NGSI-LD clause 4.11 and Table 6.19.3.1-1.
///
/// A temporal query carries `timeproperty`, `lastN` and the aggregation itself (Table 5.2.21-1); without one, they
/// stand alone in a [`DefaultRange`]. The range converts from either, or from the builder of either, which is built
/// when the request is sent.
///
/// ```
/// use ngsi_ld::{client::TemporalRange, query::temporal_query};
///
/// let since: TemporalRange = temporal_query::after("2024-05-01T10:00:00Z".parse()?)
///     .last_n(5)
///     .into();
/// let latest: TemporalRange = temporal_query::default_range().last_n(5).into();
/// assert_ne!(since, latest);
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemporalRange(Range);

/// The two ranges a [`TemporalRange`] holds, each as the caller gave it. Each builder is boxed: it carries the
/// problems found so far, and the two differ widely in size.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Range {
    /// The instances a temporal query selects.
    Query(Box<TemporalQueryBuilder>),
    /// The instances of the broker's default range.
    Default(Box<DefaultRangeBuilder>),
}

/// A [`TemporalRange`], built.
pub(super) enum BuiltRange {
    /// The temporal query.
    Query(TemporalQuery),
    /// The default range.
    Default(DefaultRange),
}

impl TemporalRange {
    /// Builds the range, reporting its problems as a refused request.
    pub(super) fn build<E>(self) -> Result<BuiltRange, ClientError<E>> {
        match self.0 {
            Range::Query(builder) => build(*builder).map(BuiltRange::Query),
            Range::Default(builder) => build(*builder).map(BuiltRange::Default),
        }
    }
}

impl BuiltRange {
    /// The selection a request writes.
    pub(super) const fn selection(&self) -> TemporalSelection<'_> {
        match self {
            Self::Query(query) => TemporalSelection::Query(query),
            Self::Default(range) => TemporalSelection::Default(range),
        }
    }
}

/// The instances a temporal query selects.
impl From<TemporalQueryBuilder> for TemporalRange {
    fn from(builder: TemporalQueryBuilder) -> Self {
        Self(Range::Query(Box::new(builder)))
    }
}

/// The instances a temporal query already built selects.
impl From<TemporalQuery> for TemporalRange {
    fn from(query: TemporalQuery) -> Self {
        Self(Range::Query(Box::new(query.into())))
    }
}

/// The instances of the broker's default range.
impl From<DefaultRangeBuilder> for TemporalRange {
    fn from(builder: DefaultRangeBuilder) -> Self {
        Self(Range::Default(Box::new(builder)))
    }
}

/// The instances of a default range already built.
impl From<DefaultRange> for TemporalRange {
    fn from(range: DefaultRange) -> Self {
        Self(Range::Default(Box::new(range.into())))
    }
}
