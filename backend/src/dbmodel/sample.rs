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

use super::device;

//####################
//# - struct: Sample for Database Insertion
//####################
#[derive(Debug)]
pub struct Sample {
    pub vol_avg: Option<f64>,
    pub vol_peak: Option<f64>,
    pub temperature: Option<f64>,
    pub rel_humidity: Option<f64>,
    pub battery: f64,
    pub battery_voltage_nowifi: f64,
    pub battery_voltage_wifi: f64,
}

impl Sample {
    /// Insert this sample into a `sqlite` database.
    #[tracing::instrument(level = tracing::Level::INFO, skip(db))]
    pub async fn insert(&self, db: &sqlx::SqlitePool, ttn_id: &str) -> Result<(), sqlx::Error> {
        let mut tx = db.begin().await?;

        // [Query] INSERT new device, if it doesn't already exist.
        sqlx::query(
            "INSERT INTO devices (ttn_id, source)
                VALUES (?1, ?2)
                ON CONFLICT(ttn_id) DO NOTHING",
        )
        .bind(ttn_id)
        .bind(device::Source::Physical)
        .execute(&mut *tx)
        .await?;

        // [Query] INSERT new battery-state report for this device.
        sqlx::query(
            "INSERT INTO device_states (device_id, status, battery)
                SELECT id, ?2, ?3 FROM devices
                    WHERE ttn_id = ?1",
        )
        .bind(ttn_id)
        .bind(device::Status::Online)
        .bind(self.battery)
        .execute(&mut *tx)
        .await?;

        // [Query] INSERT a (measurement) sample for the device.
        //
        // NOTE: Any `Option` fields in `sample` will be inserted as `NULL`.
        sqlx::query(
            "INSERT INTO device_samples (
                device_id,
                vol_avg,
                vol_peak,
                temperature,
                rel_humidity,
                battery_voltage_nowifi,
                battery_voltage_wifi
            )
                SELECT id, ?2, ?3, ?4, ?5, ?6, ?7 FROM devices
                    WHERE ttn_id = ?1",
        )
        .bind(ttn_id)
        .bind(self.vol_avg)
        .bind(self.vol_peak)
        .bind(self.temperature)
        .bind(self.rel_humidity)
        .bind(self.battery_voltage_nowifi)
        .bind(self.battery_voltage_wifi)
        .execute(&mut *tx)
        .await?;

        // Commit queries to the database, then wait for it to land.
        tx.commit().await?;

        Ok(())
    }
}
