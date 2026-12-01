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

use super::device;

//####################
//# - struct: Sample for Database Insertion
//####################
#[derive(Debug)]
pub struct Geolocation {
    pub latitude: Option<String>,
    pub longitude: Option<String>,
}

impl Geolocation {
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
            "INSERT INTO device_states (device_id, status, latitude, longitude)
                SELECT id, ?2, ?3, ?4 FROM devices WHERE ttn_id = ?1",
            ttn_id,
            device::Status::Online,
            &self.latitude,
            &self.longitude
        )
        .execute(&mut *tx)
        .await?;

        // Commit queries to the database, then wait for it to land.
        tx.commit().await?;

        Ok(())
    }
}
