//! The Temporal API operations (NGSI-LD clauses 5.6.11 to 5.6.16, 5.7.3 and 5.7.4), as builders that finish with
//! `send()`.

use crate::{
    client::{Answering, ClientError, OutcomeOnly, Transport, route::Route},
    http::{
        TemporalUpsertOutcome,
        operation::{
            AddTemporalAttributes,
            ArgumentError,
            CreateOrUpdateSimplifiedTemporalEvolution,
            CreateOrUpdateTemporalEvolution,
            DeleteAttributeInstance,
            DeleteTemporalAttribute,
            DeleteTemporalEvolution,
            InstancePaging,
            InstanceSelection,
            ModifyAttributeInstance,
        },
    },
    model::{
        Attribute,
        AttributeName,
        EntityId,
        Input,
        InstanceId,
        Lossless,
        Tenant,
        evolution::{SimplifiedTemporalInput, TemporalAttributes, TemporalEntity},
    },
    query::Locality,
};
use bon::bon;
use std::num::NonZeroU64;

mod built_query;
pub(super) mod querying;
mod ranges;
pub(super) mod retrieving;

/// The Temporal API operations of a [`Client`](crate::client::Client), from
/// [`Client::temporal`](crate::client::Client::temporal).
///
/// Each operation is a builder that finishes with `send()`.
///
/// Retrieve and Query Temporal Evolution exist once per representation (`retrieve`, `retrieve_values`,
/// `retrieve_aggregated`, and the same for `query`) and once per completeness (`retrieve_projected` and the
/// others), so the type of the answer follows the format asked for. A broker that cannot answer at once answers 206
/// Partial Content (clause 6.3.10): the answer's [`Coverage`](crate::http::Coverage) says so and gives the
/// temporal query of the rest of the range.
///
/// A query finishes with `send()` or, for complete entities, with `overlapping_pages()`, as a query of
/// [`Entities`](crate::client::Entities) does. Either walks over the entities: each page tells which part of the time range
/// it covers.
///
/// ```
/// # use bytes::Bytes;
/// # use http::{Request, Response, StatusCode};
/// # use std::convert::Infallible;
/// # struct Offline;
/// # impl ngsi_ld::client::Transport for Offline {
/// #     type Error = Infallible;
/// #     async fn send(&self, _: Request<Bytes>) -> Result<Response<Bytes>, Infallible> {
/// #         let mut response = Response::new(Bytes::from_static(
/// #             concat!(
/// #                 r#"[{"id": "urn:ngsi-ld:Vehicle:B9211", "type": "Vehicle","#,
/// #                 r#" "speed": [{"type": "Property", "value": 80,"#,
/// #                 r#" "observedAt": "2018-08-01T12:05:00Z"}]}]"#
/// #             )
/// #             .as_bytes(),
/// #         ));
/// #         *response.status_mut() = StatusCode::OK;
/// #         Ok(response)
/// #     }
/// # }
/// use ngsi_ld::{
///     client::Client,
///     query::{projection, temporal_query},
/// };
///
/// async fn recent_speeds(client: &Client<Offline>) -> anyhow::Result<usize> {
///     let page = client
///         .temporal()
///         .query(temporal_query::after("2018-08-01T12:00:00Z".parse()?).last_n(10))
///         .entity_type("Vehicle")
///         .pick(projection::attributes(["speed"]))
///         .send()
///         .await?;
///     Ok(page.items().len())
/// }
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Temporal<'c, T, M = OutcomeOnly> {
    /// Where the calls go: the client, and the snapshot they are aimed at.
    route: Route<'c, T, M>,
}

impl<'c, T, M> Temporal<'c, T, M> {
    /// The handle sending its calls through `route`.
    pub(crate) const fn new(route: Route<'c, T, M>) -> Self {
        Self { route }
    }
}

/// `firstN` and `offsetN` as the client takes them: a `firstN` of 0 is refused, since ETSI TS 104 176 Table
/// 6.4.7.3-1 makes it a positive integer.
fn instance_paging<E>(first_n: Option<u64>, offset_n: Option<u64>) -> Result<InstancePaging, ClientError<E>> {
    let first_n = first_n
        .map(|count| NonZeroU64::new(count).ok_or(ClientError::Request(ArgumentError::ZeroFirstN.into())))
        .transpose()?;
    Ok(InstancePaging { first_n, offset_n })
}

#[bon]
impl<T: Transport, M: Answering> Temporal<'_, T, M> {
    /// Create or Update Temporal Evolution of an Entity (clause 6.18.3.1): creates the temporal evolution, or adds
    /// the instances sent to the one that exists.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the broker refuses the temporal evolution or the call fails.
    #[builder(finish_fn = send)]
    pub async fn create_or_update(
        &self,
        #[builder(start_fn)] entity: &TemporalEntity<Input>,
        #[builder(default)] form: Lossless,
        #[builder(default)] locality: Locality,
        tenant: Option<&Tenant>,
    ) -> Result<M::Answer<TemporalUpsertOutcome>, ClientError<T::Error>> {
        self.route
            .send_with_locality(locality, &CreateOrUpdateTemporalEvolution::builder().entity(entity).form(form).build(), tenant)
            .await
    }

    /// Create or Update Temporal Evolution of an Entity (clause 6.18.3.1) with the temporal evolution in simplified
    /// temporal representation (clause 5.2.20).
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the broker refuses the temporal evolution or the call fails.
    #[builder(finish_fn = send)]
    pub async fn create_or_update_simplified(
        &self,
        #[builder(start_fn)] entity: &SimplifiedTemporalInput,
        #[builder(default)] locality: Locality,
        tenant: Option<&Tenant>,
    ) -> Result<M::Answer<TemporalUpsertOutcome>, ClientError<T::Error>> {
        self.route
            .send_with_locality(locality, &CreateOrUpdateSimplifiedTemporalEvolution { entity }, tenant)
            .await
    }

    /// Add Attributes to Temporal Evolution of an Entity (clause 6.20.3.1).
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the temporal evolution does not exist, the broker refuses the instances, or
    /// the call fails.
    #[builder(finish_fn = send)]
    pub async fn add_attributes(
        &self,
        #[builder(start_fn)] id: &EntityId,
        #[builder(start_fn)] attributes: &TemporalAttributes<Input>,
        #[builder(default)] form: Lossless,
        #[builder(default)] locality: Locality,
        tenant: Option<&Tenant>,
    ) -> Result<M::Answer<()>, ClientError<T::Error>> {
        self.route
            .send_with_locality(
                locality,
                &AddTemporalAttributes::builder().id(id).attributes(attributes).form(form).build(),
                tenant,
            )
            .await
    }

    /// Delete Attribute from Temporal Evolution of an Entity (clause 6.21.3.1): removes the evolution of the
    /// default instance, of one dataset, or of every instance.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the entity or the attribute does not exist or the call fails.
    #[builder(finish_fn = send)]
    pub async fn delete_attribute(
        &self,
        #[builder(start_fn)] id: &EntityId,
        #[builder(start_fn)] name: &AttributeName,
        #[builder(default)] instances: InstanceSelection<'_>,
        #[builder(default)] locality: Locality,
        tenant: Option<&Tenant>,
    ) -> Result<M::Answer<()>, ClientError<T::Error>> {
        self.route
            .send_with_locality(
                locality,
                &DeleteTemporalAttribute::builder().id(id).name(name).instances(instances).build(),
                tenant,
            )
            .await
    }

    /// Modify Attribute Instance in Temporal Evolution of an Entity (clause 6.22.3.1): replaces the instance
    /// `instance_id` of the attribute `name` with `instance`.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the entity, the attribute or the instance does not exist, the broker refuses
    /// the instance, or the call fails.
    #[builder(finish_fn = send)]
    pub async fn modify_instance(
        &self,
        #[builder(start_fn)] id: &EntityId,
        #[builder(start_fn)] name: &AttributeName,
        #[builder(start_fn)] instance_id: &InstanceId,
        #[builder(start_fn)] instance: &Attribute<Input>,
        #[builder(default)] form: Lossless,
        #[builder(default)] locality: Locality,
        tenant: Option<&Tenant>,
    ) -> Result<M::Answer<()>, ClientError<T::Error>> {
        let modify = ModifyAttributeInstance::builder()
            .id(id)
            .name(name)
            .instance_id(instance_id)
            .instance(instance)
            .form(form)
            .build();
        self.route.send_with_locality(locality, &modify, tenant).await
    }

    /// Delete Attribute Instance from Temporal Evolution of an Entity (clause 6.22.3.2).
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the entity, the attribute or the instance does not exist or the call fails.
    #[builder(finish_fn = send)]
    pub async fn delete_instance(
        &self,
        #[builder(start_fn)] id: &EntityId,
        #[builder(start_fn)] name: &AttributeName,
        #[builder(start_fn)] instance_id: &InstanceId,
        #[builder(default)] locality: Locality,
        tenant: Option<&Tenant>,
    ) -> Result<M::Answer<()>, ClientError<T::Error>> {
        self.route
            .send_with_locality(locality, &DeleteAttributeInstance { id, name, instance_id }, tenant)
            .await
    }

    /// Delete Temporal Evolution of an Entity (clause 6.19.3.2).
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the temporal evolution does not exist or the call fails.
    #[builder(finish_fn = send)]
    pub async fn delete(
        &self,
        #[builder(start_fn)] id: &EntityId,
        #[builder(default)] locality: Locality,
        tenant: Option<&Tenant>,
    ) -> Result<M::Answer<()>, ClientError<T::Error>> {
        self.route.send_with_locality(locality, &DeleteTemporalEvolution { id }, tenant).await
    }
}
