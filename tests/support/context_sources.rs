//! The context source registration shared by the test crates that register one.

use ngsi_ld::{
    model::{EntityTypeName, Input},
    registration::{CSourceRegistration, EntityInfo, RegistrationInfo},
};

/// A context source providing the `speed` of every vehicle.
pub(crate) fn vehicle_source() -> CSourceRegistration<Input> {
    let vehicle_speed = RegistrationInfo::builder()
        .entities([EntityInfo::new("Vehicle".parse::<EntityTypeName>().unwrap())])
        .property_names(["speed"])
        .build()
        .unwrap();
    CSourceRegistration::builder("http://my.csource.org:1026/")
        .information([vehicle_speed])
        .build()
        .unwrap()
}
