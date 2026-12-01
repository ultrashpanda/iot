// iot/backend: sleep_checkin.rs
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

//! Schema for measurement sample, sent by MCU over Port 2 of LoRaWAN.

use crate::dbmodel;

//####################
//# - struct: MCU Measurement
//####################
/// Model of a measurement taken
#[derive(Debug, Clone, PartialEq)]
pub struct SleepCheckin {
    // Duration of sleep that's still remaining.
    pub sleep_remaining: Option<core::time::Duration>,
    // Battery remaining, in 0..1.
    pub battery: f64,
}

//####################
//# - impl: 1 + 7*n Bytes ===> uplink::Geolocation
//####################
impl From<[u8; 3]> for SleepCheckin {
    fn from(bytes: [u8; 3]) -> Self {
        // [Parse] Raw geolocation data from raw bytes, according to schema.
        //
        // 0       => AP Count (u8; 0 indicates failure)
        // 7*n + (1-6) => MAC Address (u8 bytes; big-endian)
        // 7*n + (7)   => Signal Strength (i8; 2's complement; 0xBF = 065dBm)
        SleepCheckin {
            sleep_remaining: {
                let raw_mins = u16::from_be_bytes([bytes[0], bytes[1]]);
                (raw_mins != 0).then(|| core::time::Duration::from_mins(raw_mins as u64))
            },

            battery: f64::from(bytes[2]) / f64::from(u8::MAX),
        }
    }
}
//####################
//# - impl: uplink::SleepCheckin ===> dbmodel::SleepCheckin
//####################
impl From<SleepCheckin> for dbmodel::SleepCheckin {
    fn from(sleep_checkin: SleepCheckin) -> Self {
        Self {
            sleep_remaining: sleep_checkin.sleep_remaining,
            battery: sleep_checkin.battery,
        }
    }
}
