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

//####################
//# - struct: Device for Database Read
//####################
#[derive(Debug, sqlx::FromRow)]
pub struct Device {
    /// Unique identifier (name) of the device on "The Things Network".
    pub ttn_id: String,
    /// Human-readable name of the device.
    pub name: Option<String>,

    /// Whether the device is physical or simulated.
    pub source: Source,

    /// Whether the device is online, offline or sleeping.
    pub status: Status,
    /// Last known latitude of the device.
    pub latitude: Option<String>,
    /// Last known longitude of the device.
    pub longitude: Option<String>,

    /// Last known average loundness level (in dB) at the device, if any.
    pub vol_avg: Option<f64>,
    /// Last known peak loundness level (in dB) at the device, if any.
    pub vol_peak: Option<f64>,

    /// Last known temperature at the device, if any.
    pub temperature: Option<f64>,
    /// Last known relative humidity at the device, if any.
    pub rel_humidity: Option<f64>,
}

impl Device {
    #[tracing::instrument(level = tracing::Level::INFO, skip(db))]
    pub async fn read_all(
        db: &sqlx::SqlitePool,
    ) -> Result<impl Iterator<Item = Self>, sqlx::Error> {
        // Query the database for "devices".
        let dbrows = sqlx::query_as::<_, Device>(
            "SELECT d.ttn_id, d.name, d.source,
                COALESCE(s.status, 'offline') AS status,
                p.latitude, p.longitude,
                m.vol_avg, m.vol_peak, m.temperature, m.rel_humidity
            FROM devices d
            LEFT JOIN device_states s ON s.id = (
                SELECT id FROM device_states
                WHERE device_id = d.id
                ORDER BY recorded_at DESC, id DESC LIMIT 1)
            LEFT JOIN device_states p ON p.id = (
                SELECT id FROM device_states
                WHERE device_id = d.id
                    AND latitude IS NOT NULL AND longitude IS NOT NULL
                ORDER BY recorded_at DESC, id DESC LIMIT 1)
            LEFT JOIN device_samples m ON m.id = (
                SELECT id FROM device_samples
                WHERE device_id = d.id
                ORDER BY recorded_at DESC, id DESC LIMIT 1)
            ORDER BY d.ttn_id",
        )
        .fetch_all(db)
        .await?;

        Ok(dbrows.into_iter())
    }
}

//####################
//# - struct: Device Status Response
//####################
#[derive(Debug, sqlx::Type)]
#[sqlx(rename_all = "lowercase")]
pub enum Status {
    /// Device is currently online.
    Online,
    /// Device is currently offline.
    Offline,
    /// Device is currently sleeping.
    Sleeping,
}

//####################
//# - struct: Device Source Response
//####################
#[derive(Debug, sqlx::Type)]
#[sqlx(rename_all = "lowercase")]
pub enum Source {
    /// Device exists
    Physical,
    /// Device was simulated by the backend.
    Simulated,
}
