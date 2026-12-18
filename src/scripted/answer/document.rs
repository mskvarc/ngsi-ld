//! The answer of a retrieval of one document other than an entity: a subscription, a registration, a discovery
//! document, a stored `@context` (NGSI-LD Tables 6.9.3.1-1, 6.11.3.1-1, 6.13.3.1-1, 6.25.3.1-2 to 6.28.3.1-1 and
//! 6.30.3.1-2), a snapshot, an entity map or the identity of a context source: 200 with the document.

use crate::{
    http::operation::{
        RetrieveAttributeInfo,
        RetrieveAttributes,
        RetrieveEntityMap,
        RetrieveEntityTypeInfo,
        RetrieveEntityTypes,
        RetrieveRegistration,
        RetrieveSnapshot,
        RetrieveSourceIdentity,
        RetrieveSubscription,
        ServeContext,
        ServeContextDetails,
        ServeContextWithCore,
        UpdateSnapshot,
        subscription::resource::SubscriptionResource,
    },
    model::{
        Context,
        ContextMetadata,
        ContextSourceIdentity,
        LocalContext,
        NgsiLdMediaType,
        Output,
        RawJson,
        discovery::{AttributeInfo, AttributeList, EntityTypeInfo, EntityTypeList},
    },
    registration::{CSourceRegistration, EntityMap},
    scripted::answer::{context::Compacted, encoded::EncodedAnswer},
    snapshot::Snapshot,
    subscription::Subscription,
};
use http::StatusCode;
use jstrict::Value as Json;

/// The answer holding `body`, a document whose terms are compacted with an `@context` (clause 6.3.6).
fn document(body: Compacted) -> EncodedAnswer {
    EncodedAnswer::compacted(StatusCode::OK, body)
}

answerable!(infallible |identity: &ContextSourceIdentity| document(Compacted::Documents(identity.render())) => [] RetrieveSourceIdentity);
answerable!(infallible |snapshot: &Snapshot<Output>| document(Compacted::Documents(snapshot.render())) => [] RetrieveSnapshot<'_>, [] UpdateSnapshot<'_>);
answerable!(infallible |registration: &CSourceRegistration<Output>| document(Compacted::Documents(registration.render())) => [] RetrieveRegistration<'_>);
answerable!(infallible |subscription: &Subscription<Output, K>| document(Compacted::Documents(subscription.render())) => [K: SubscriptionResource] RetrieveSubscription<'_, K>);
answerable!(infallible |map: &EntityMap| document(Compacted::Documents(map.render())) => [] RetrieveEntityMap<'_>);
answerable!(infallible |types: &EntityTypeList| document(Compacted::Documents(types.render())) => [] RetrieveEntityTypes);
answerable!(infallible |info: &EntityTypeInfo| document(Compacted::Documents(info.render())) => [] RetrieveEntityTypeInfo<'_>);
answerable!(infallible |attributes: &AttributeList| document(Compacted::Documents(attributes.render())) => [] RetrieveAttributes);
answerable!(infallible |info: &AttributeInfo| document(Compacted::Documents(info.render())) => [] RetrieveAttributeInfo<'_>);
answerable!(infallible |metadata: &ContextMetadata| document(Compacted::Closed(metadata.render())) => [] ServeContextDetails<'_>);

// A served `@context` is a JSON-LD context document, which is itself the context of terms and is compacted with none,
// so it carries no `Link`.
answerable!(
    infallible |context: &Context| EncodedAnswer::json(
        StatusCode::OK,
        &RawJson::from_json(Json::Object(LocalContext::object(context, []))),
        NgsiLdMediaType::Json,
    ) =>
    [] ServeContext<'_>,
    [] ServeContextWithCore<'_>,
);
