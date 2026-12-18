//! The answer of a creation the broker names in a `Location` (NGSI-LD clauses 6.8.3.1, 6.10.3.1, 6.12.3.1 and
//! 6.29.3.1): 201 with the `Location` and no body.

use crate::{
    http::{
        ResourceCreated,
        operation::{AddContext, CloneSnapshot, CreateSnapshot, CreateSubscription, RegisterContextSource, subscription::resource::SubscriptionResource},
    },
    scripted::answer::encoded::{EncodedAnswer, Unencodable},
};
use http::StatusCode;

/// The answer of `outcome`.
fn encode<I>(outcome: &ResourceCreated<I>) -> Result<EncodedAnswer, Unencodable> {
    EncodedAnswer::empty(StatusCode::CREATED).with_location(&outcome.location)
}

answerable!(
    encode =>
    [K: SubscriptionResource] CreateSubscription<'_, K>,
    [] RegisterContextSource<'_>,
    [] CreateSnapshot<'_>,
    [] CloneSnapshot<'_>,
    [] AddContext<'_>,
);
