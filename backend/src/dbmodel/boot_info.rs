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

use super::device;

//####################
//# - struct: Boot Information for Database Insertion
//####################
#[derive(Debug)]
pub struct BootInfo {
    /// Firmware version (major).
    pub firmware_version_major: u8,
    /// Firmware version (minor).
    pub firmware_version_minor: u8,
    /// Cause of reset
    pub reset_cause: ResetCause,
    /// Boot count
    pub boot_count: u16,
}

impl BootInfo {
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

        // [Query] INSERT a boot record for the device.
        sqlx::query!(
            "INSERT INTO device_boots (
                device_id, firmware_version_major, firmware_version_minor, reset_cause, boot_count
            )
                SELECT id, ?2, ?3, ?4, ?5 FROM devices WHERE ttn_id = ?1",
            ttn_id,
            self.firmware_version_major,
            self.firmware_version_minor,
            self.reset_cause,
            self.boot_count as i64,
        )
        .execute(&mut *tx)
        .await?;

        // Commit queries to the database, then wait for it to land.
        tx.commit().await?;

        Ok(())
    }
}

//####################
//# - struct: Cause of Reset
//####################
bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct ResetCause: u32 {
        const POWER_ON = 0x01;
        const RESET_PIN = 0x02;
        const BROWN_OUT = 0x04;
        const WATCHDOG_RESET = 0x08;
        const REMOTE_REBOOT = 0x10;
    }
}
impl sqlx::Type<sqlx::Sqlite> for ResetCause {
    fn type_info() -> sqlx::sqlite::SqliteTypeInfo {
        <i64 as sqlx::Type<sqlx::Sqlite>>::type_info()
    }
    fn compatible(ty: &sqlx::sqlite::SqliteTypeInfo) -> bool {
        <i64 as sqlx::Type<sqlx::Sqlite>>::compatible(ty)
    }
}

impl<'q> sqlx::Encode<'q, sqlx::Sqlite> for ResetCause {
    fn encode_by_ref(
        &self,
        buf: &mut <sqlx::Sqlite as sqlx::Database>::ArgumentBuffer,
    ) -> Result<sqlx::encode::IsNull, sqlx::error::BoxDynError> {
        <i64 as sqlx::Encode<'q, sqlx::Sqlite>>::encode_by_ref(&(self.bits() as i64), buf)
    }
}

impl<'r> sqlx::Decode<'r, sqlx::Sqlite> for ResetCause {
    fn decode(
        value: <sqlx::Sqlite as sqlx::Database>::ValueRef<'r>,
    ) -> Result<Self, sqlx::error::BoxDynError> {
        let raw = <i64 as sqlx::Decode<'r, sqlx::Sqlite>>::decode(value)?;
        let bits = u32::try_from(raw)?;
        ResetCause::from_bits(bits)
            .ok_or_else(|| format!("invalid ResetCause bits: {bits:#x}").into())
    }
}
