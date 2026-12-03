// iot/backend: geolocation.rs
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

//! Handling of geolocation data from the uplink, which includes

//####################
//# - struct: MCU Measurement
//####################
/// Model of a measurement taken
#[derive(Debug, Clone, PartialEq)]
pub struct Geolocation {
    pub ap_count: u8,

    /// MACs and RSSIs of each detected SSID, sorted by descending signal strength.
    pub ap_macs: Vec<(macaddr::MacAddr6, f64)>,
}

//####################
//# - impl: 1 + 7*n Bytes ===> uplink::Geolocation
//####################
impl TryFrom<&[u8]> for Geolocation {
    type Error = GeolocationFromBytesError;

    #[tracing::instrument(level = tracing::Level::DEBUG)]
    fn try_from(bytes: &[u8]) -> Result<Self, Self::Error> {
        // Parse the number of mac addresses.
        let (&ap_count, macs_rssis_bytes) = bytes
            .split_first()
            .ok_or(GeolocationFromBytesError::BytesLenIsZero)?;
        let num_mac_addrs = macs_rssis_bytes
            .len()
            .checked_div_exact(7)
            .ok_or(GeolocationFromBytesError::BytesLenMalformed)?;

        if num_mac_addrs == usize::from(ap_count) {
            // [Parse] Raw geolocation data from raw bytes, according to schema.
            //
            // 0           => AP Count (u8; 0 indicates failure)
            // 7*n + (1-6) => MAC Address (u8 bytes; big-endian)
            // 7*n + (7)   => Signal Strength (i8; 2's complement; 0xBF = 065dBm)
            Ok(Geolocation {
                ap_count,
                ap_macs: (0..num_mac_addrs)
                    .map(|n| {
                        let mac = macaddr::MacAddr6::new(
                            bytes[1 + 7 * n],
                            bytes[2 + 7 * n],
                            bytes[3 + 7 * n],
                            bytes[4 + 7 * n],
                            bytes[5 + 7 * n],
                            bytes[6 + 7 * n],
                        );
                        //let rssi = f64::from(bytes[7 + 7 * n] as i8);
                        //
                        // [HACK]
                        // - Actual is +128 (0x00 <=> 0x7F).
                        // - Spec states i8 by 2's complement (0x80 <=> 0xFF).
                        let rssi_byte = bytes[7 + 7 * n];

                        let rssi = f64::from({
                            // => If the MCU doesn't follow the spec, shift back down.
                            if rssi_byte < 0x80 {
                                i16::from(rssi_byte) - 128

                            // => If the MCU follows the spec, just cast to i8.
                            } else {
                                i16::from(rssi_byte as i8)
                            }
                        });

                        (mac, rssi)
                    })
                    .collect(),
            })
        } else {
            // [Case] First byte must match the number of found MAC addresses.
            Err(GeolocationFromBytesError::ApCountDoesntMatch)
        }
    }
}

/// Error encountered while converting a bytes-array (`&[u8]`) to a [`Geolocation`].
#[derive(Debug, thiserror::Error)]
pub enum GeolocationFromBytesError {
    #[error("unable to parse bytes into geolocation, since the length of the bytes array is zero")]
    BytesLenIsZero,

    #[error(
        "unable to parse bytes into geolocation, since the number of bytes cannot be expressed as `1 + (7 * n)` for some integer `n`"
    )]
    BytesLenMalformed,

    #[error(
        "unable to parse bytes into geolocation, since the AP count (first byte) does not match the actual number of MAC addresses found in the payload"
    )]
    ApCountDoesntMatch,
}
