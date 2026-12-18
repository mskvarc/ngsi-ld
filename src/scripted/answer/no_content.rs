//! The answer of an operation that succeeds without a body: 204 No Content.

use crate::{
    http::operation::{
        AddTemporalAttributes,
        DeleteAttributeInstance,
        DeleteContext,
        DeleteEntityMap,
        DeleteRegistration,
        DeleteSnapshot,
        DeleteSubscription,
        DeleteTemporalAttribute,
        DeleteTemporalEvolution,
        ModifyAttributeInstance,
        UpdateEntityMap,
        UpdateRegistration,
        UpdateSubscription,
        subscription::resource::SubscriptionResource,
    },
    scripted::answer::encoded::EncodedAnswer,
};
use http::StatusCode;

// A success without a body is 204, with neither a body nor a `Link` (clause 6.3.6).
answerable!(
    infallible |(): &()| EncodedAnswer::empty(StatusCode::NO_CONTENT) =>
    [] DeleteSnapshot<'_>,
    [] DeleteTemporalEvolution<'_>,
    [] DeleteRegistration<'_>,
    [] DeleteEntityMap<'_>,
    [] DeleteAttributeInstance<'_>,
    [] AddTemporalAttributes<'_>,
    [] ModifyAttributeInstance<'_>,
    [] DeleteTemporalAttribute<'_>,
    [] UpdateRegistration<'_>,
    [K: SubscriptionResource] UpdateSubscription<'_, K>,
    [K: SubscriptionResource] DeleteSubscription<'_, K>,
    [] DeleteContext<'_>,
    [] UpdateEntityMap<'_>,
);
