// iot/backend: devices.rs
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

use super::Device;
use crate::dbmodel;

//####################
//# - struct: Devices
//####################
#[derive(Debug, garde::Validate, utoipa::ToSchema, serde::Serialize, serde::Deserialize)]
pub struct Devices {
    #[garde(dive)]
    pub devices: Vec<Device>,
}

impl Devices {
    pub fn from_db(
        dbdevices: impl IntoIterator<Item = dbmodel::Device>,
    ) -> Result<Self, impl IntoIterator<Item = garde::Report>> {
        use itertools::Itertools;

        // Attempt to convert each dbmodel::Device into a response::Device.
        let (devices, convert_errors) = dbdevices
            .into_iter()
            .map(Device::try_from)
            .partition_result::<Vec<_>, Vec<_>, _, _>();

        // Return devices if there were no conversion errors.
        if convert_errors.is_empty() {
            Ok(Self { devices })
        } else {
            Err(convert_errors)
        }
    }
}
