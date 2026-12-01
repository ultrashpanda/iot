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
