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

use super::device;

//####################
//# - struct: Sample for Database Insertion
//####################
#[derive(Debug)]
pub struct SleepCheckin {
    // Duration of sleep that's still remaining.
    pub sleep_remaining: Option<core::time::Duration>,
    // Battery remaining, in 0..1.
    pub battery: f64,
}

impl SleepCheckin {
    /// Insert this sample into a `sqlite` database.
    #[tracing::instrument(level = tracing::Level::INFO, skip(db))]
    pub async fn insert(&self, db: &sqlx::SqlitePool, ttn_id: &str) -> Result<(), sqlx::Error> {
        let mut tx = db.begin().await?;

        // [Query] INSERT new device, if it doesn't already exist.
        sqlx::query!(
            "INSERT INTO devices (ttn_id, source)
                VALUES (?1, ?2)
                ON CONFLICT(ttn_id) DO NOTHING",
            ttn_id,
            device::Source::Physical
        )
        .execute(&mut *tx)
        .await?;

        // [Query] INSERT a state for the device.
        sqlx::query!(
            "INSERT INTO device_states (device_id, status, battery, wakeup_in_nanos)
                SELECT id, ?2, ?3, ?4 FROM devices WHERE ttn_id = ?1",
            ttn_id,
            device::Status::Sleeping,
            &self.battery,
            &self
                .sleep_remaining
                .map(|sleep_remaining| sleep_remaining.as_nanos() as i64),
        )
        .execute(&mut *tx)
        .await?;

        // Commit queries to the database, then wait for it to land.
        tx.commit().await?;

        Ok(())
    }
}
