// iot/backend: device.rs
// Copyright (C) 2026 iot/backend Project Contributors
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

use crate::dbmodel;

//####################
//# - struct: Device Response
//####################
#[derive(Debug, garde::Validate, utoipa::ToSchema, serde::Serialize, serde::Deserialize)]
pub struct Device {
    /// Unique identifier (name) of the device.
    #[garde(length(max = 100))]
    pub id: String,

    /// Human-readable name of the device.
    #[garde(length(max = 100))]
    pub name: String,

    //####################
    //# - Device Status
    //####################
    /// Whether the device is online or offline.
    #[garde(dive)]
    pub status: Status,

    /// Whether the device is physical or simulated.
    #[garde(dive)]
    pub source: Source,

    //####################
    //# - GPS Location
    //####################
    /// Last known latitude of the device.
    //#[garde(pattern(
    //    r"^(\+|-)?(?:90(?:(?:\.0{1,6})?)|(?:[0-9]|[1-8][0-9])(?:(?:\.[0-9]{1,6})?))$"
    //))]
    #[garde(length(max = 100))]
    pub latitude: Option<String>,

    /// Last known longitude of the device.
    //#[garde(pattern(
    //    r"^(\+|-)?(?:180(?:(?:\.0{1,6})?)|(?:[0-9]|[1-9][0-9]|1[0-7][0-9])(?:(?:\.[0-9]{1,6})?))$"
    //))]
    #[garde(length(max = 100))]
    pub longitude: Option<String>,

    //####################
    //# - Sensor Data (Latest)
    //####################
    /// Last known average loundness level (in dB) at the device, if any.
    #[garde(range(min = 0.0, max = 200.0))]
    pub noise_avg: Option<f64>,
    /// Last known peak loundness level (in dB) at the device, if any.
    #[garde(range(min = 0.0, max = 200.0))]
    pub noise_peak: Option<f64>,

    //####################
    //# - Sensor Data (Latest)
    //####################
    /// Last known temperature at the device, if any.
    #[garde(range(min = -100.0, max = 200.0))]
    pub temperature: Option<f64>,

    /// Last known humidity at the device, if any.
    #[garde(range(min = 0.0, max = 1.0))]
    pub humidity: Option<f64>,
}

//####################
//# - struct: Device Status Response
//####################
#[derive(Debug, garde::Validate, utoipa::ToSchema, serde::Serialize, serde::Deserialize)]
pub enum Status {
    /// Device is currently online.
    Online,

    /// Device is currently offline.
    Offline,
}

//####################
//# - struct: Device Source Response
//####################
#[derive(Debug, garde::Validate, utoipa::ToSchema, serde::Serialize, serde::Deserialize)]
pub enum Source {
    /// Device exists
    Physical,

    /// Device was simulated by the backend.
    Simulated,
}

//####################
//# - impl: dbmodel::Device ===> response::Device
//####################
impl TryFrom<dbmodel::Device> for Device {
    type Error = garde::error::Report;

    #[tracing::instrument(level = tracing::Level::DEBUG)]
    fn try_from(device: dbmodel::Device) -> Result<Self, Self::Error> {
        let ttn_id = device.ttn_id;
        Ok(garde::Unvalidated::new(Self {
            id: ttn_id.clone(),
            name: device.name.unwrap_or(ttn_id),
            status: device.status.into(),
            source: device.source.into(),
            latitude: device.latitude,
            longitude: device.longitude,
            noise_avg: device.vol_avg,
            noise_peak: device.vol_peak,
            temperature: device.temperature,
            humidity: device.rel_humidity,
        })
        .validate()?
        .into_inner())
    }
}

impl From<dbmodel::device::Status> for Status {
    fn from(status: dbmodel::device::Status) -> Self {
        match status {
            dbmodel::device::Status::Online => Status::Online,
            dbmodel::device::Status::Offline => Status::Offline,
            dbmodel::device::Status::Sleeping => Status::Offline,
        }
    }
}

impl From<dbmodel::device::Source> for Source {
    fn from(source: dbmodel::device::Source) -> Self {
        match source {
            dbmodel::device::Source::Physical => Source::Physical,
            dbmodel::device::Source::Simulated => Source::Simulated,
        }
    }
}
