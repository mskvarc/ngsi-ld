//! The answer of a Retrieve Entity or Retrieve Temporal Evolution operation, and of the creation of an entity map
//! (NGSI-LD clauses 5.7.1, 5.7.3, 5.14.4, 5.14.5, 6.5.3.1, 6.19.3.1, 6.34.3 and 6.35.3).

use crate::{
    http::{
        Coverage,
        ResponseContext,
        ResponseError,
        ResultStatus,
        headers::{NgsiLdEntityMap, NgsiLdWarnings, OptionalHeader, SpecVersion, ngsild_warning::combine},
        operation::TemporalSelection,
        response::{Success, classify},
        response_links::{IntervalLinks, ResponseLinks},
        result_headers::ResultHeaders,
    },
    model::{Completeness, Output, evolution::TemporalEntity},
    query::temporal_query::TemporalProperty,
};
use bon::bon;
use bytes::Bytes;
use http::{Response, StatusCode};
use url::Url;

/// What Retrieve Entity and Retrieve Temporal Evolution return.
///
/// It holds the entity (or, for a flattened join, the entities), with the location of the Entity map the broker used
/// (NGSI-LD clause 6.5.3.1), the version it amended the payload to when it answered 203 (clause 4.3.6.8), the warnings
/// it attached when a distributed part of the retrieval was served from a cache or behaved abnormally (clause 6.3.17),
/// and, for a temporal evolution, the part of the requested time range a 206 Partial Content covers (clause 6.3.10)
/// and the links to the neighbouring pages of its attribute instances (`intervalafter` and `intervalbefore`, ETSI TS
/// 104 176 clause 6.4.7.3).
///
/// The creation of an entity map (Tables 6.34.3.1-1 to 6.35.3.2-1) answers with the same parts: the map in the body,
/// and its location in `NGSILD-EntityMap`.
///
/// Like a [`Page`](crate::http::Page), it is read leniently: a malformed `NGSILD-EntityMap` is kept as
/// [`OptionalHeader::Malformed`] and a `Preference-Applied` without a readable `ngsi-ld` version is ignored, so the
/// entity is never lost to a header.
#[derive(Debug, Clone, PartialEq)]
pub struct Retrieved<T> {
    /// The entity or entities.
    body: T,
    /// The entity map, version, warnings and coverage the headers carry.
    headers: ResultHeaders,
    /// The neighbouring pages of the attribute instances.
    intervals: IntervalLinks,
    /// The success status the broker answered.
    status: StatusCode,
}

#[bon]
impl<T> Retrieved<T> {
    /// Starts the builder of a retrieval as a broker answers it, for a test double or a scripted answer: the body,
    /// the status and the headers a response carries.
    ///
    /// The `Content-Range` of a 206 Partial Content answer is part of its [`ResultStatus`] (clause 6.3.10).
    ///
    /// ```
    /// use http::StatusCode;
    /// use ngsi_ld::http::Retrieved;
    ///
    /// let retrieved = Retrieved::builder().body("vehicle").build();
    /// assert_eq!(retrieved.status(), StatusCode::OK);
    /// assert!(retrieved.coverage().is_whole());
    /// assert!(retrieved.entity_map().is_absent());
    /// ```
    #[builder]
    pub fn new(
        /// The entity, the entities of a flattened join, or the other document retrieved.
        body: T,
        /// The success status: [`ResultStatus::Ok`] by default.
        #[builder(default)]
        status: ResultStatus,
        /// The entity map the broker used (`NGSILD-EntityMap`, clause 6.5.3.1).
        entity_map: Option<NgsiLdEntityMap>,
        /// The version the payload conforms to (`Preference-Applied`, clause 6.3.6).
        preference_applied: Option<SpecVersion>,
        /// The warnings of a distributed operation (`NGSILD-Warning`, clause 6.3.17).
        warnings: Option<NgsiLdWarnings>,
        /// The next page of the attribute instances in ascending order (`rel="intervalafter"`).
        interval_after: Option<Url>,
        /// The next page of the attribute instances in descending order (`rel="intervalbefore"`).
        interval_before: Option<Url>,
    ) -> Retrieved<T> {
        let code = status.code();
        Retrieved {
            body,
            headers: ResultHeaders::of(status, entity_map, preference_applied, warnings),
            intervals: IntervalLinks {
                after: interval_after,
                before: interval_before,
            },
            status: code,
        }
    }
}

impl<T> Retrieved<T> {
    /// The success status the broker answered: 200 OK, 203 Non-Authoritative Information when it amended the payload
    /// to another version (clause 4.3.6.8), 206 Partial Content when a temporal evolution covers part of its range
    /// (clause 6.3.10), or 201 Created for the entity map a creation returned. A temporal evolution joined with the
    /// rest of its range has the status of the last answer, as it has the coverage of the last.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        self.status
    }

    /// The entity, or the entities of a flattened join.
    #[must_use]
    pub const fn body(&self) -> &T {
        &self.body
    }

    /// Takes the entity, or the entities of a flattened join.
    #[must_use]
    pub fn into_body(self) -> T {
        self.body
    }

    /// The location of the entity map the broker used, which it returns when the request asked for one
    /// (`NGSILD-EntityMap`, clause 6.5.3.1).
    #[must_use]
    pub const fn entity_map(&self) -> &OptionalHeader<NgsiLdEntityMap> {
        &self.headers.entity_map
    }

    /// The NGSI-LD version the broker says the payload conforms to (`Preference-Applied`, clause 6.3.6).
    #[must_use]
    pub const fn preference_applied(&self) -> Option<&SpecVersion> {
        self.headers.preference_applied.as_ref()
    }

    /// The warnings the broker attached when a distributed part of the retrieval was served from a cache or behaved
    /// abnormally (`NGSILD-Warning`, clause 6.3.17); [`OptionalHeader::Absent`] when it attached none.
    #[must_use]
    pub const fn warnings(&self) -> &OptionalHeader<NgsiLdWarnings> {
        &self.headers.warnings
    }

    /// The part of the requested time range the answer covers: [`Coverage::Partial`] when Retrieve Temporal
    /// Evolution answered 206 Partial Content (clause 6.3.10), [`Coverage::Whole`] otherwise.
    /// [`Coverage::following_query`] is the temporal query of the rest of the range.
    #[must_use]
    pub const fn coverage(&self) -> &Coverage {
        &self.headers.coverage
    }

    /// The entity map, version, warnings and coverage the headers carry.
    #[cfg(feature = "scripted")]
    pub(crate) const fn result_headers(&self) -> &ResultHeaders {
        &self.headers
    }

    /// The URL of the next page of the attribute instances, in ascending order of their timestamps, when the broker
    /// links it (`rel="intervalafter"`, ETSI TS 104 176 clause 6.4.7.3), resolved against the URL of the request.
    #[must_use]
    pub const fn interval_after(&self) -> Option<&Url> {
        self.intervals.after.as_ref()
    }

    /// The URL of the next page of the attribute instances, in descending order of their timestamps, when the broker
    /// links it (`rel="intervalbefore"`, ETSI TS 104 176 clause 6.4.7.3), resolved against the URL of the request.
    #[must_use]
    pub const fn interval_before(&self) -> Option<&Url> {
        self.intervals.before.as_ref()
    }

    /// Reads a retrieval whose status is one of `statuses`, its body with `read`, and its links against the URL of
    /// the request in `context`.
    pub(crate) fn decode(
        context: &ResponseContext,
        response: Response<Bytes>,
        statuses: &[StatusCode],
        read: impl FnOnce(&Success) -> Result<T, ResponseError>,
    ) -> Result<Retrieved<T>, ResponseError> {
        let response = classify(response)?;
        if !statuses.contains(&response.status()) {
            return Err(response.unexpected());
        }
        Ok(Retrieved {
            body: read(&response)?,
            headers: ResultHeaders::read(&response),
            intervals: ResponseLinks::read(&response, context).intervals,
            status: response.status(),
        })
    }
}

impl<C: Completeness> Retrieved<TemporalEntity<Output, C>> {
    /// This answer joined with `later`, the answer for the rest of the time range of a request that selected its
    /// instances with `selection` (clause 6.3.10): the instances of both (see [`TemporalEntity::absorb`]), only the
    /// last `lastN` of each attribute when the request has one (see [`TemporalEntity::absorb_last`]), the warnings
    /// of both, and the coverage, links and status of `later`; the entity map and the version are this answer's.
    pub(crate) fn followed_by(mut self, later: Retrieved<TemporalEntity<Output, C>>, selection: TemporalSelection<'_>) -> Retrieved<TemporalEntity<Output, C>> {
        match selection.last_n() {
            // Without a `timeproperty`, `lastN` counts by `observedAt` (clause 4.11).
            Some(last_n) => self
                .body
                .absorb_last(later.body, last_n, selection.time_property().unwrap_or(TemporalProperty::ObservedAt)),
            None => self.body.absorb(later.body),
        }
        self.headers.warnings = combine(self.headers.warnings, later.headers.warnings);
        self.headers.coverage = later.headers.coverage;
        self.intervals = later.intervals;
        self.status = later.status;
        self
    }

    /// This answer joined with `later`, the page of attribute instances one of its interval links pointed at (ETSI
    /// TS 104 176 clause 6.4.7.3): the instances of both (see [`TemporalEntity::absorb`]), the warnings of both, and
    /// the coverage, links and status of `later`; the entity map and the version are this answer's. Every instance is
    /// kept: `firstN` and `lastN` size the pages of the instances, so the pages together hold the whole range.
    pub(crate) fn followed_by_interval(mut self, later: Retrieved<TemporalEntity<Output, C>>) -> Retrieved<TemporalEntity<Output, C>> {
        self.body.absorb(later.body);
        self.headers.warnings = combine(self.headers.warnings, later.headers.warnings);
        self.headers.coverage = later.headers.coverage;
        self.intervals = later.intervals;
        self.status = later.status;
        self
    }
}
