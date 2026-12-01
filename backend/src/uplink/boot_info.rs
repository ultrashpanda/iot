// iot/backend: boot_info.rs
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
//# - struct: Boot Information
//####################
/// Model of a measurement taken
#[derive(Debug, Clone, PartialEq)]
pub struct BootInfo {
    /// Firmware version, given as (major, minor).
    pub firmware_version: [u8; 2],
    /// Cause of reset
    pub reset_cause: ResetCause,
    /// Boot count
    pub boot_count: u16,
}

//####################
//# - Bitfalgs: Cause of reset
//####################
bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct ResetCause: u8 {
        const POWER_ON = 0x01;
        const RESET_PIN = 0x02;
        const BROWN_OUT = 0x04;
        const WATCHDOG_RESET = 0x08;
        const REMOTE_REBOOT = 0x10;
    }
}

//####################
//# - impl: 1 + 7*n Bytes ===> uplink::Geolocation
//####################
impl TryFrom<[u8; 5]> for BootInfo {
    type Error = BootInfoFromBytesError;

    fn try_from(bytes: [u8; 5]) -> Result<Self, Self::Error> {
        // [Parse] Raw geolocation data from raw bytes, according to schema.
        //
        // 0       => AP Count (u8; 0 indicates failure)
        // 7*n + (1-6) => MAC Address (u8 bytes; big-endian)
        // 7*n + (7)   => Signal Strength (i8; 2's complement; 0xBF = 065dBm)
        Ok(BootInfo {
            firmware_version: [bytes[0], bytes[1]],
            reset_cause: ResetCause::from_bits(bytes[2])
                .ok_or(BootInfoFromBytesError::UnrecognizedBytePattern)?,
            boot_count: u16::from_be_bytes([bytes[3], bytes[4]]),
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BootInfoFromBytesError {
    #[error("unable to parse reset cause from unrecognized byte pattern")]
    UnrecognizedBytePattern,
}

//####################
//# - impl: uplink::BootInfo ===> dbmodel::BootInfo
//####################
impl From<BootInfo> for dbmodel::BootInfo {
    fn from(boot_info: BootInfo) -> Self {
        Self {
            firmware_version_major: boot_info.firmware_version[0],
            firmware_version_minor: boot_info.firmware_version[1],
            reset_cause: dbmodel::boot_info::ResetCause::from_bits_retain(
                boot_info.reset_cause.bits().into(),
            ),
            boot_count: boot_info.boot_count,
        }
    }
}
