// iot/backend: sample.rs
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

//! Schema for measurement sample, sent by MCU over Port 1 of LoRaWAN.
//!
//! Puzzled out from `33ed68e555a76bb701618bf60bd1d53d1783596c`.

use crate::dbmodel;

//####################
//# - struct: MCU Measurement
//####################
/// Model of a measurement taken
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    /// Average volume (`leq` over the last 10sec), in dB.
    pub vol_avg: Option<f64>,
    /// Peak volume (largest 125ms block), in dB.
    pub vol_peak: Option<f64>,

    /// Number of phones nearby.
    pub phones_nearby: Option<u16>,

    /// Current temperature, in degrees C.
    pub temperature: Option<f64>,
    /// Current relative humidity, in %.
    pub rel_humidity: Option<f64>,

    /// Latest battery capacity, in %.
    pub battery: f64,
    /// Latest battery voltage (wifi off), in volts.
    pub battery_voltage_nowifi: f64,
    /// Latest battery voltage (wifi on), in volts.
    pub battery_voltage_wifi: f64,

    /// Raw measurement flags, kept for anything not modelled above.
    pub flags: SampleFlags,
}

//####################
//# - bitflags: Measurement Information
//####################
bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct SampleFlags: u8 {
        /// Deprecated since firmware v0.7.
        const WIFI_NETWORK_COUNT_MODE = 0x01;

        /// Error in (DHT22) sensor.
        ///
        /// # Interpretation
        /// Temperature and relative humidity measurements are invalid.
        const DHT_ERROR = 0x02;

        /// Clipping in microphone.
        ///
        /// # Interpretation
        /// dB readings are now a lower bound.
        const MIC_CLIPPED = 0x04;

        /// Error in WiFi module.
        ///
        /// # Interpretation
        /// Number of nearby devices is invalid.
        const WIFI_ERROR = 0x08;

        /// Size of list of nearby wifi devices exceeded size of device buffer.
        ///
        /// # Interpretation
        /// Number of nearby devices is now a lower bound.
        const DEVICE_LIST_FULL = 0x10;

        /// Lowest voltage w/wifi on is below 4300mV.
        ///
        /// # Interpretation
        /// The WiFi module is at risk of being damage when the voltage is below 4300mV.
        ///
        /// _The immediate fix is to replace the device's battery._
        const BATT_LOW_WIFI = 0x20;

        /// Error in microphone.
        ///
        /// # Interpretation
        /// dB readins are invalid.
        const MIC_ERROR = 0x40;

        /// Reserved.
        ///
        /// # Interpretation
        /// This bit pattern should not be used, or produced an error.
        const RESERVED = 0x80;
    }
}

impl SampleFlags {
    /// Whether the device reports a working microphone.
    #[inline(always)]
    pub fn is_mic_ok(&self) -> bool {
        !self.contains(SampleFlags::MIC_ERROR)
    }
    /// Whether the device reports working wifi.
    #[inline(always)]
    pub fn is_wifi_ok(&self) -> bool {
        !self.contains(SampleFlags::WIFI_ERROR)
    }
    /// Whether the device reports a working DHT22 module, for temp/RH.
    #[inline(always)]
    pub fn is_dht_ok(&self) -> bool {
        !self.contains(SampleFlags::DHT_ERROR)
    }

    /// Whether the device reports clipping in the microphone sample.
    #[inline(always)]
    #[allow(dead_code)]
    pub fn is_mic_clipped(&self) -> bool {
        !self.contains(SampleFlags::MIC_CLIPPED)
    }
    /// Whether the device reports that its list of nearby wifi devices is full.
    #[inline(always)]
    #[allow(dead_code)]
    pub fn is_wifilist_full(&self) -> bool {
        !self.contains(SampleFlags::DEVICE_LIST_FULL)
    }
}

//####################
//# - impl: 11 Bytes ===> uplink::Sample
//####################
impl TryFrom<[u8; 11]> for Sample {
    type Error = SampleFromBytesError;

    #[tracing::instrument(level = tracing::Level::DEBUG)]
    fn try_from(bytes: [u8; 11]) -> Result<Self, Self::Error> {
        // [Parse] Measurement flags from eigth byte.
        let flags =
            SampleFlags::from_bits(bytes[7]).ok_or(SampleFromBytesError::InvalidFlags { bytes })?;

        // [Parse] Measurement data from raw bytes, according to schema.
        //
        // 0   => Average Volume (2*byte; dB)
        // 1   => Peak Volume (2*byte; dB)
        // 2-3 => Phones Nearby (u16; big-endian)
        // 4-5 => Temperature (i16; big-endian; 2's complement; degrees C)
        // 6   => Rel. Humidity (0..1)
        // 7   => Flags
        // 8   => Battery (0..1)
        // 9   => Battery Voltage w/o Wifi (2000 + 20*byte; mV)
        // 10   => Battery Voltage w/Wifi (2000 + 20*byte; mV)
        let byte_to_db = |byte: u8| (flags.is_mic_ok() && byte != 0).then(|| f64::from(byte) / 2.0);
        let byte_to_volts = |byte: u8| f64::from(2000 + 20 * u16::from(byte)) / 1000.0;
        Ok(Sample {
            vol_avg: byte_to_db(bytes[0]),
            vol_peak: byte_to_db(bytes[1]),
            phones_nearby: flags
                .is_wifi_ok()
                .then(|| u16::from_be_bytes([bytes[2], bytes[3]])),
            temperature: flags
                .is_dht_ok()
                .then(|| f64::from(i16::from_be_bytes([bytes[4], bytes[5]])) / 10.),
            rel_humidity: flags
                .is_dht_ok()
                .then(|| f64::from(bytes[6]) / f64::from(u8::MAX)),
            battery: f64::from(bytes[8]) / f64::from(u8::MAX),
            battery_voltage_nowifi: byte_to_volts(bytes[9]),
            battery_voltage_wifi: byte_to_volts(bytes[10]),
            flags,
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SampleFromBytesError {
    #[error("unable to parse measurement from bytes, due to invalid flags")]
    InvalidFlags { bytes: [u8; 11] },
}

//####################
//# - impl: uplink::Sample ===> dbmodel::Sample
//####################
impl From<Sample> for dbmodel::Sample {
    fn from(uplink_sample: Sample) -> Self {
        Self {
            vol_avg: uplink_sample.vol_avg,
            vol_peak: uplink_sample.vol_peak,
            temperature: uplink_sample.temperature,
            rel_humidity: uplink_sample.rel_humidity,
            battery: uplink_sample.battery,
            battery_voltage_nowifi: uplink_sample.battery_voltage_nowifi,
            battery_voltage_wifi: uplink_sample.battery_voltage_wifi,
        }
    }
}
