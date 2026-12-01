// iot/backend: serve.rs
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

use crate::{api, dbmodel, downlink, ttn, uplink, util};

//####################
//# - struct: Run Arguments
//###################
#[derive(clap::Parser, Debug, Clone)]
pub struct ServeArgs {
    #[command(flatten)]
    verbosity: clap_verbosity_flag::Verbosity,

    /// URL over which to bind the HTTP API.
    #[arg(long, env = "URL")]
    url: url::Url,
    /// Port over which to serve the HTTP API.
    #[arg(long, env = "PORT", default_value_t = 3192)]
    port: u16,
    /// URLs from which any clients respecting CORS may access the HTTP API.
    #[arg(long, env = "CORS_ALLOWED_ORIGINS", value_delimiter = ',')]
    cors_allowed_origins: Vec<url::Url>,

    /// URL with which to connect to a `sqlite` database.
    #[arg(long, env = "SQLITE_URI")]
    sqlite_uri: sqlx::sqlite::SqliteConnectOptions,
    #[arg(long, env = "SQLITE_MAX_CONNECTIONS", default_value_t = 8)]
    sqlite_max_connections: u32,

    #[arg(long, env = "MQTT_HOST")]
    mqtt_host: String,
    #[arg(long, env = "MQTT_PORT", default_value_t = 8883)]
    mqtt_port: u16,
    #[arg(long, env = "MQTT_ID", default_value = "soundscape-backend")]
    mqtt_id: String,

    #[arg(long, env = "TTN_APP_ID")]
    ttn_app_id: String,
    #[arg(long, env = "TTN_TENANT_ID")]
    ttn_tenant_id: String,
    #[arg(long, env = "TTN_API_KEY_PATH")]
    ttn_api_key_path: std::path::PathBuf,

    #[arg(long, env = "GOOGLE_API_KEY_PATH")]
    google_api_key_path: std::path::PathBuf,
}

//####################
//# - fn: Serve the IoT Backend
//####################
pub async fn serve(serve_args: ServeArgs) -> Result<(), ServeError> {
    use futures_concurrency::future::TryJoin;

    //####################
    //# - [Init] Logging
    //####################
    // Create a `tracing` subscriber, which formats & prints messages to stdout.
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(serve_args.verbosity)
        .finish();

    // Use it as the global default subscriber.
    tracing::subscriber::set_global_default(subscriber)
        .expect("[BUG] unable to set global default `tracing::subscriber`");

    //####################
    //# - [Init] Database & API, TTN-MQTT Client, TCP Listener
    //####################
    // Connect to the database and run migrations.
    //
    // NOTE: Create the database if it doesn't already exist.
    let init_db_and_api = tokio::task::spawn(async move {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(serve_args.sqlite_max_connections)
            .connect_with(serve_args.sqlite_uri.create_if_missing(true))
            .await
            .map_err(ServeError::SqliteConnectFailed)?;

        tracing::info!(?db, "initialized database");

        // Execute database migrations, to enforce a particular shape of data.
        //
        // NOTE: By default, migrations in `./migrations` (from project root) are embedded in
        // the binary for use here.
        sqlx::migrate!().run(&db).await?;

        tracing::info!(?db, "finished database migrations");

        // Initialize the API.
        let api_router = api::init(db.clone(), &serve_args.cors_allowed_origins)
            .await
            .map_err(ServeError::InitApi)?;

        tracing::info!(?db, "initialized api router");

        Ok::<_, ServeError>((db, api_router))
    });

    // Initialize the MQTT-based link to TTN, for uplinks/downlinks.
    let init_ttn_link = tokio::task::spawn(async move {
        ttn::Link::new(serve_args.ttn_app_id.clone(), {
            // Configure the TTN-MQTT connection.
            let mut mqtt_options = rumqttc::MqttOptions::new(
                serve_args.mqtt_id,
                serve_args.mqtt_host,
                serve_args.mqtt_port,
            );

            // Securely set credentials for the TTN-MQTT connection.
            let (ttn_app_id, ttn_tenant_id) = (serve_args.ttn_app_id, serve_args.ttn_tenant_id);
            let mqtt_username = std::format!("{ttn_app_id}@{ttn_tenant_id}");
            util::with_secret(&serve_args.ttn_api_key_path, async |ttn_api_key| {
                let mqtt_password = ttn_api_key;
                mqtt_options.set_credentials(mqtt_username, mqtt_password);
            })
            .await
            .map_err(ServeError::ReadTtnApiKey)?;

            tracing::info!(?ttn_app_id, ?ttn_tenant_id, "mqtt credentials set");

            // Fix packet size and insist on TLS-based transport.
            mqtt_options.set_max_packet_size(256 * 1024, 256 * 1024);
            mqtt_options.set_transport(rumqttc::Transport::tls_with_config(
                rumqttc::TlsConfiguration::Native,
            ));

            mqtt_options
        })
        .await
        .map_err(ServeError::InitTtnLink)
    });

    // Initialize the TCP listener on the given valid IP address.
    let init_tcp_listener = tokio::task::spawn(async move {
        tokio::net::TcpListener::bind((std::net::Ipv4Addr::UNSPECIFIED, serve_args.port)).await
    });

    // Wait for DB and TTN Link to initialize.
    let (_db_and_api, _ttn_link, _tcp_listener) =
        (init_db_and_api, init_ttn_link, init_tcp_listener)
            .try_join()
            .await
            .map_err(ServeError::InitFailed)?;
    let (db, api_router) = _db_and_api?;
    let (ttn_link, tx_downlink) = _ttn_link?;
    let tcp_listener = _tcp_listener.map_err(ServeError::BindTcpListener)?;

    tracing::info!("initialization done");

    //####################
    //# - [Serve] Spawn Servers
    //####################
    // Spawn the HTTP server, allowing the frontend to communicate with us.
    let http_server = tokio::task::spawn(async { axum::serve(tcp_listener, api_router).await });

    // Spawn listener(s) for the TTN link.
    //
    // NOTE: This listens for uplinks from TTN, but also listens for local downlink requests sent via `tx_downlink`.
    let ttn_server = tokio::task::spawn(async {
        ttn_link.listen(async move |ttn_message| {
         match ttn_message {
             ttn::Message::Join => {
                 tracing::warn!("no handler for TTN 'join' message");
             }
             ttn::Message::Up { topic, uplink } => {
                 // Log the parsed uplink.
                 tracing::info!(?uplink, "handling ttn uplink");

                 // Handle the TTN payload, depending on the f_port.
                 let ttn_payload = uplink.uplink_message.frm_payload;
                 match uplink.uplink_message.f_port {
                     //####################
                     //# - [1 | Sample] Measurement Sample
                     //####################
                     1 => {
                         // Parse sample data from the TTN payload.
                         let Ok(sample_bytes) = <[u8; 11]>::try_from(ttn_payload.as_ref())
                             .inspect_err(|err|{
                                 tracing::error!(?err, "unable to parse sample-data payload")
                             })
                         else {
                             return
                         };

                         // Parse sample data from payload bytes.
                         let Ok(sample) = uplink::Sample::try_from(sample_bytes)
                             .inspect_err(|err| {
                                 tracing::error!(?err, "unable to parse sample-data payload")
                             })
                         else {
                             return
                         };

                         // Log the parsed sample.
                         tracing::info!(?sample, "parsed measurement sample");

                         // Cast & push sample data to the database.
                         let dbsample: dbmodel::Sample = sample.into();
                         let Ok(_) = dbsample
                             .insert(&db, topic.dev_id)
                             .await
                             .inspect_err(|err| {
                                 tracing::error!(?err, "unable to insert sample data into database")
                             })
                         else {
                             return
                         };

                         // Use a downlink to ask this device to blink in acknowledgement.
                         //
                         // NOTE: When the LED blinks, it means that the previous sample was
                         // correctly received.
                         let Ok(_) = tx_downlink
                             .try_send((
                                 topic.dev_id.into(),
                                 ttn::Downlink {
                                     downlinks: std::vec![ttn::DownlinkMessage {
                                         f_port: 1,
                                         frm_payload: downlink::Command::Blink.to_be_bytes().into(),
                                         priority: "NORMAL".into(),
                                     }],
                                 },
                             ))
                             .inspect_err(|err| {
                                 tracing::error!(?err, "unable to send post-sample downlink");
                             }) else {
                                 return
                             };

                         tracing::info!("queued blink-downlink after successful uplink-sample handling")
                     }
                     //####################
                     //# - [2 | Geolocation] Geolocation Payload
                     //####################
                     2 => {
                         // Parse the raw geolocation data from the TTN payload.
                         let Ok(geolocation) = uplink::Geolocation::try_from(ttn_payload.as_ref())
                             .inspect_err(|err| {
                                 tracing::error!(?err, "unable to send post-sample downlink");
                             })
                         else {
                             return
                         };

                         // Log the parsed geolocation data.
                         tracing::info!("parsed geolocation info");

                         // Use Google's geolocation service to get GPS coords.
                         if !geolocation.ap_macs.is_empty() {
                             let Ok([latitude, longitude]) = util::with_secret(
                                 &serve_args.google_api_key_path,
                                 async |google_api_key| {
                                     util::google_geolocate(&google_api_key, &geolocation.ap_macs)
                                         .await
                                 },
                             )
                             .await
                             .inspect_err(|err| {
                                 tracing::error!(?err, "unable to use secret Google API key")
                             })
                             .map_err(|_| ())
                             .and_then(|geolocate_result| {
                                 geolocate_result
                                 .inspect_err(|err| {
                                     tracing::error!(?err, ?geolocation, "unable to geolocate using provided MAC addresses")
                                 })
                                 .map_err(|_| ())
                             }) else {
                                 return
                             };

                             // Wrap the latitude/longitude in a dbmodel::Geolocation.
                             let dbgeolocation = dbmodel::Geolocation {
                                 latitude: Some(latitude),
                                 longitude: Some(longitude),
                             };

                             // Insert GPS coordinates into the database.
                             let Ok(_) = dbgeolocation
                                 .insert(&db, topic.dev_id)
                                 .await
                                 .inspect_err(|err| {
                                     tracing::error!(?err, "unable to insert GPS location into database")
                                 })
                             else {
                                 return
                             };
                         }

                         tracing::info!("done handling geolocation");
                     }
                     //####################
                     //# - [3 | Sleep Check-In] Sleep Check-In Payload
                     //####################
                     3 => {
                         // Parse sleep check-in data from the TTN payload.
                         let Ok(sleep_checkin_bytes) = <[u8; 3]>::try_from(ttn_payload.as_ref())
                             .inspect_err(|err|{
                                 tracing::error!(?err, "unable to parse sleep check-in payload")
                             })
                         else {
                             return
                         };

                         // Parse sleep check-in data from payload bytes.
                         let sleep_checkin: uplink::SleepCheckin = sleep_checkin_bytes.into();

                         // Log the parsed sleep check-in.
                         tracing::info!(?sleep_checkin, "parsed sleep check-in");

                         // Cast & push sleep check-in data to the database.
                         let dbsleep_checkin: dbmodel::SleepCheckin = sleep_checkin.into();
                         let Ok(_) = dbsleep_checkin
                             .insert(&db, topic.dev_id)
                             .await
                             .inspect_err(|err| {
                                 tracing::error!(?err, "unable to insert sample data into database")
                             })
                         else {
                             return
                         };

                         tracing::info!("done handling sleep check-in");
                     }
                     //####################
                     //# - [4 | Boot Info ] Boot Info Payload
                     //####################
                     4 => {
                         // Parse sleep check-in data from the TTN payload.
                         let Ok(boot_info_bytes) = <[u8; 5]>::try_from(ttn_payload.as_ref())
                             .inspect_err(|err|{
                                 tracing::error!(?err, "unable to parse boot info payload")
                             })
                         else {
                             return
                         };

                         // Parse sample data from payload bytes.
                         let Ok(boot_info) = uplink::BootInfo::try_from(boot_info_bytes)
                             .inspect_err(|err| {
                                 tracing::error!(?err, "unable to parse boot info payload")
                             })
                         else {
                             return
                         };

                         // Log the parsed sleep check-in.
                         tracing::info!(?boot_info, "parsed boot info");

                         // Cast & push sleep check-in data to the database.
                         let dbboot_info: dbmodel::BootInfo = boot_info.into();
                         let Ok(_) = dbboot_info
                             .insert(&db, topic.dev_id)
                             .await
                             .inspect_err(|err| {
                                 tracing::error!(?err, "unable to insert boot info into database")
                             })
                         else {
                             return
                         };

                         tracing::info!("done handling boot info");
                     }

                     //####################
                     //# - [*] Unknown FPort
                     //####################
                     _ => tracing::error!(?uplink.uplink_message.f_port, "encountered unexpected f_port while parsing uplink payload"),
                 }
             }
             ttn::Message::DownQueued => {
                 tracing::warn!("no handler for TTN 'down/queued' message");
             }
             ttn::Message::DownSent => {
                 tracing::warn!("no handler for TTN 'down/queued' message");
             }
             ttn::Message::DownAck => {
                 tracing::warn!("no handler for TTN 'down/ack' message");
             }
             ttn::Message::DownNack => {
                 tracing::warn!("no handler for TTN 'down/nack' message");
             }
             ttn::Message::DownFailed => {
                 tracing::warn!("no handler for TTN 'down/failed' message");
             }
             ttn::Message::ServiceData => {
                 tracing::warn!("no handler for TTN 'service/data' message");
             }
             ttn::Message::LocationSolved => {
                 tracing::warn!("no handler for TTN 'location/solved' message");
             }
         }
     }).await
    });

    //####################
    //# - [Finish] Await w/Error Handling
    //####################
    // Wait for all listeners to finish.
    let (ttn_server_result, http_server_result) = (ttn_server, http_server)
        .try_join()
        .await
        .map_err(ServeError::ServeFailed)?;

    tracing::info!("shutting down");

    // [TTN-MQTT] Handle errors.
    let (mqtt_bus_result, downlink_bus_result) =
        ttn_server_result.map_err(ServeError::ShutdownTtnLink)?;
    mqtt_bus_result.map_err(ServeError::ShutdownMqttBus)?;
    downlink_bus_result.map_err(ServeError::ShutdownDownlinkBus)?;

    // [HTTP] Handle errors.
    http_server_result.map_err(ServeError::ShutdownHttpServer)?;

    Ok(())
}

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error(transparent)]
    SqliteConnectFailed(sqlx::Error),

    #[error(transparent)]
    DatabaseMigrationsFailed(#[from] sqlx::migrate::MigrateError),

    #[error(transparent)]
    InitApi(axum::http::header::InvalidHeaderValue),

    #[error(transparent)]
    ReadTtnApiKey(std::io::Error),

    #[error(transparent)]
    InitTtnLink(rumqttc::ClientError),

    #[error(transparent)]
    BindTcpListener(std::io::Error),

    #[error(transparent)]
    InitFailed(tokio::task::JoinError),

    #[error(transparent)]
    ServeFailed(tokio::task::JoinError),

    #[error(transparent)]
    ShutdownTtnLink(tokio::task::JoinError),

    #[error(transparent)]
    ShutdownMqttBus(ttn::link::MqttBusError),

    #[error(transparent)]
    ShutdownDownlinkBus(ttn::link::DownlinkBusError),

    #[error(transparent)]
    ShutdownHttpServer(std::io::Error),
}

impl ServeError {
    pub fn exitcode(&self) -> sysexits::ExitCode {
        match self {
            ServeError::SqliteConnectFailed(_) => sysexits::ExitCode::Config,
            ServeError::DatabaseMigrationsFailed(_) => sysexits::ExitCode::Unavailable,
            ServeError::InitApi(_) => sysexits::ExitCode::Unavailable,
            ServeError::ReadTtnApiKey(_) => sysexits::ExitCode::Config,
            ServeError::InitTtnLink(_) => sysexits::ExitCode::Software,
            ServeError::BindTcpListener(_) => sysexits::ExitCode::Software,
            ServeError::InitFailed(_) => sysexits::ExitCode::Software,
            ServeError::ServeFailed(_) => sysexits::ExitCode::Software,
            ServeError::ShutdownTtnLink(_) => sysexits::ExitCode::Software,
            ServeError::ShutdownMqttBus(_) => sysexits::ExitCode::Software,
            ServeError::ShutdownDownlinkBus(_) => sysexits::ExitCode::Software,
            ServeError::ShutdownHttpServer(_) => sysexits::ExitCode::Software,
        }
    }
}
