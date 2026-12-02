// iot/backend: build.rs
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

use sqlx::{ConnectOptions, Connection};
use std::{env, error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    // Re-run, recompile whenever a migration is added/changed.
    println!("cargo:rerun-if-changed=migrations");

    // Load the cargo manifest, migrations, and DB from the output directory.
    //
    // NOTE: We delete the existing database, to ensure we're starting from scratch.
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let migrations = manifest.join("migrations");
    let db = PathBuf::from(env::var("OUT_DIR")?).join("schema.db");
    let _ = std::fs::remove_file(&db); // always start from scratch

    // Start up tokio and do the migrations w/a simple sqlite connection.
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let mut conn = sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&db)
                .create_if_missing(true)
                .connect()
                .await?;
            sqlx::migrate::Migrator::new(migrations.as_path())
                .await?
                .run(&mut conn)
                .await?;
            conn.close().await?;
            Ok::<_, Box<dyn Error>>(())
        })?;

    // Ensure the path uses slashes normalized to any platform (lookin' at you Windows!).
    let path = db.display().to_string().replace('\\', "/");

    // Set an ENVVAR to help sqlx find the database at build-time.
    println!("cargo:rustc-env=DATABASE_URL=sqlite://{path}");

    // Set an ENVVAR to tell sqlx that it's in "online mode".
    println!("cargo:rustc-env=SQLX_OFFLINE=false");

    Ok(())
}
