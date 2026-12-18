//! The broker's default range of instances, which a Retrieve Temporal Evolution sent without a temporal query asks
//! for (NGSI-LD clause 6.3.10, Table 6.19.3.1-1).

use crate::{
    model::Duration,
    query::temporal_query::{AggregationMethods, TemporalProperty, builders::DefaultRangeBuilder},
};
use std::num::NonZeroU64;

/// The instances of the broker's default range, which a Retrieve Temporal Evolution asks for when it carries no
/// temporal query.
///
/// NGSI-LD clause 6.3.10 and Table 6.19.3.1-1.
///
/// Table 6.19.3.1-1 makes `timerel` optional: without it the broker applies its own default range, and
/// `timeproperty`, `lastN` and the aggregation stand alone, `lastN` keeping the last instances by `timeproperty`
/// (clause 5.7.3.4). Built by [`default_range`](crate::query::temporal_query::default_range), or with no member by
/// `DefaultRange::default()`.
///
/// ```
/// use ngsi_ld::query::temporal_query::{self, DefaultRange, TemporalProperty};
///
/// let last_two = temporal_query::default_range()
///     .time_property(TemporalProperty::ModifiedAt)
///     .last_n(2)
///     .build()?;
/// assert_ne!(last_two, DefaultRange::default());
/// assert!(temporal_query::default_range().last_n(0).build().is_err());
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct DefaultRange {
    /// `timeproperty`, when one is named.
    pub(super) time_property: Option<TemporalProperty>,
    /// `lastN`.
    pub(super) last_n: Option<NonZeroU64>,
    /// `aggrMethods`.
    pub(super) aggregation_methods: Option<AggregationMethods>,
    /// `aggrPeriodDuration`.
    pub(super) aggregation_period: Option<Duration>,
}

impl DefaultRange {
    /// Ranks the instances by `property` instead of `observedAt` (`timeproperty`).
    #[must_use]
    pub fn with_time_property(self, property: TemporalProperty) -> Self {
        Self {
            time_property: Some(property),
            ..self
        }
    }

    /// Keeps only the last `count` instances per attribute and entity (`lastN`).
    #[must_use]
    pub fn with_last_n(self, count: NonZeroU64) -> Self {
        Self { last_n: Some(count), ..self }
    }

    /// Asks for the aggregation `methods` (`aggrMethods`).
    #[must_use]
    pub fn with_aggregation_methods(self, methods: AggregationMethods) -> Self {
        Self {
            aggregation_methods: Some(methods),
            ..self
        }
    }

    /// Aggregates over periods of `period` (`aggrPeriodDuration`).
    #[must_use]
    pub fn with_aggregation_period(self, period: Duration) -> Self {
        Self {
            aggregation_period: Some(period),
            ..self
        }
    }

    /// Returns the Temporal Property the instances are ranked by (`timeproperty`); `None` ranks them by
    /// `observedAt`.
    #[cfg(feature = "http")]
    pub(crate) const fn time_property(&self) -> Option<TemporalProperty> {
        self.time_property
    }

    /// Returns how many of the last instances are kept (`lastN`).
    #[cfg(feature = "http")]
    pub(crate) const fn last_n(&self) -> Option<NonZeroU64> {
        self.last_n
    }

    /// Returns the aggregation methods (`aggrMethods`).
    #[cfg(feature = "http")]
    pub(crate) const fn aggregation_methods(&self) -> Option<&AggregationMethods> {
        self.aggregation_methods.as_ref()
    }

    /// Returns the duration of each aggregation period (`aggrPeriodDuration`).
    #[cfg(feature = "http")]
    pub(crate) const fn aggregation_period(&self) -> Option<&Duration> {
        self.aggregation_period.as_ref()
    }
}

/// Starts the broker's default range of instances, with no member: a Retrieve Temporal Evolution without a
/// temporal query.
#[must_use]
pub fn default_range() -> DefaultRangeBuilder {
    DefaultRangeBuilder::from(DefaultRange::default())
}
