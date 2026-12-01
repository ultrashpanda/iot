// iot/backend: downlink.rs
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

//####################
//# - enum: Downlink Command
//####################
/// A downlink command
#[derive(Debug, Clone, PartialEq, PartialOrd)]
#[allow(dead_code)]
pub enum Command {
    /// Set the interval between measurements.
    SetInterval {
        /// Number of minutes between measurements; in minutes.
        interval: u8,
    },

    /// Set the amount of time to sniff for MACs for over wifi.
    SetSniffTime {
        /// Number of seconds to sniff for MACs when listing MACs.
        ///
        /// *Only valid* for range `5..=60`.
        duration: u8,
    },

    /// Ask the MCU to blink its LED.
    Blink,

    /// Ask the MCU to go to sleep w/regular check-ins.
    Sleep {
        /// Amount of time to sleep; in minutes.
        duration: u16,

        /// Interval between subsequent wakeup for check-in; in minutes.
        ///
        /// *Only valid* for range `5..=255`.
        checkin_interval: u8,
    },

    /// Ask the MCU to leave sleep mode.
    Wake,

    /// Ask the MCU to reboot.
    Reboot,
}

impl Command {
    /// Payload for FPort 1. Base64 it into `frm_payload`.
    #[tracing::instrument(level = tracing::Level::DEBUG)]
    pub fn to_be_bytes(&self) -> Vec<u8> {
        match self {
            Command::SetInterval {
                interval: interval_minutes,
            } => std::vec![0x01, *interval_minutes],
            Command::SetSniffTime {
                duration: duration_seconds,
            } => std::vec![0x02, *duration_seconds],
            Command::Blink => std::vec![0x03],
            Command::Sleep {
                duration: duration_minutes,
                checkin_interval: checkin_interval_minutes,
            } => {
                // Decompose the u16 duration to two bytes in big-endian order.
                let [high, low] = duration_minutes.to_be_bytes();

                // Return u16 split into bytes, respecting big-endian ordering.
                std::vec![0x04, high, low, *checkin_interval_minutes]
            }
            Command::Wake => std::vec![0x05],
            Command::Reboot => std::vec![0x06],
        }
    }
}
