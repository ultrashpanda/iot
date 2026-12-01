// iot/backend: util.rs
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
//# - fn: Read Secret
//####################
/// Securely read a secret from a file path, into a single buffer guaranteed to be zeroed after
/// leaving scope.
///
/// **You should prefer** use of [`with_secret`], since it's very easy to misuse the output of this
/// function (ex. by not consuming its contents using [`std::mem::take`], causing the secret to
/// remain in memory longer than it is needed).
#[tracing::instrument(level = tracing::Level::INFO)]
pub fn read_secret(secret_path: &std::path::Path) -> std::io::Result<zeroize::Zeroizing<String>> {
    use std::io::Read;

    // Open the file that contains the secret.
    let mut file = std::fs::File::open(secret_path)?;

    // Check for permissions of '400', avoiding race conditions by using the file handle.
    //
    // NOTE: '400' means "may only be read, not written/executed, by the owner of the file'. The
    // 'root' user may still, of course, always override this functionality.
    let file_metadata = file.metadata()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        if (file_metadata.permissions().mode() & 0o777) != 0o400 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "unable to open secret file, since its permissions are not '400'",
            ));
        }
    }
    #[cfg(not(unix))]
    {
        compile_error!(
            "no support for securely reading secrets from paths on non-unix platforms (yet)"
        )
    }

    // Allocate a "zeroizable" heap buffer for the file's contents.
    //
    // NOTE: To securely read a secret, we need to prevent copies & guarantee that the one buffer
    // that is active is guaranteed to be zeroed out, so that secrets don't linger in memory.
    let file_len = file_metadata.len() as usize;

    let mut buf = zeroize::Zeroizing::new(vec![0u8; file_len + 1]);

    // Read the exact number of bytes, trimming the extra byte after reading.
    //
    // NOTE: In principle, the file's contents could have been changed since we initialized `file`.
    // `file.read_exact` will fail if the file shrank.
    //
    // We can't detect "changed", but we can detect "grew" by trying to read one extra byte - this isn't directly a security problem, but it is iffy enough to warrant an error.
    file.read_exact(&mut buf[..file_len])?;

    // [PARSE] Try reading one extra byte, and error if that succeeds - else trim that byte.
    if file.read(&mut buf[file_len..])? != 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Interrupted,
            "unable to read secret file that grew while reading",
        ));
    }
    buf.truncate(file_len);

    // [PARSE] If the last character of the 'secret' is \n or \r, trim that out.
    while let Some(b'\n' | b'\r') = buf.last() {
        buf.pop();
    }

    // [VALIDATE] If the buffer bytes are not valid UTF-8, throw an error.
    std::str::from_utf8(&buf)
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "secret is not UTF-8"))?;

    // [PARSE] Initialize a 'String' without copies.
    //
    // NOTE: This cannot panic, since `from_utf8` was already validated.
    Ok(zeroize::Zeroizing::new(
        String::from_utf8(std::mem::take(&mut buf)).unwrap(),
    ))
}

/// Securely read a secret from a file path.
///
/// Builds on [`read_secret`] to provide an async variant.
#[tracing::instrument(level = tracing::Level::INFO)]
pub async fn read_secret_async(
    secret_path: &std::path::Path,
) -> std::io::Result<zeroize::Zeroizing<String>> {
    // The path is not secret; cloning it is fine (and needed, since the closure must be 'static).
    let secret_path = secret_path.to_path_buf();

    // Keep the current tracing span on the blocking thread.
    let span = tracing::Span::current();

    match tokio::task::spawn_blocking(move || span.in_scope(|| read_secret(&secret_path))).await {
        Ok(res) => res,
        // Re-raise the panic, matching how the sync version behaves.
        Err(e) if e.is_panic() => std::panic::resume_unwind(e.into_panic()),
        // The runtime is shutting down.
        Err(e) => Err(std::io::Error::other(e)),
    }
}

/// Securely read and use a secret from a path, guaranteeing that it is discarded as soon as
/// possible after use.
pub async fn with_secret<T>(
    secret_path: &std::path::Path,
    f: impl AsyncFnOnce(String) -> T,
) -> std::io::Result<T> {
    let mut secret = read_secret_async(secret_path).await?;
    Ok(f(std::mem::take(&mut secret)).await)
}

//####################
//# - fn: Geolocate w/Google
//####################
pub async fn google_geolocate(
    google_api_key: &str,
    ap_macs_rssis: impl IntoIterator<Item = &(macaddr::MacAddr6, f64)> + core::fmt::Debug,
) -> reqwest::Result<[String; 2]> {
    tracing::info!(?ap_macs_rssis, "geolocating w/Google API");

    let body = serde_json::json!({
        "considerIp": false,
        "wifiAccessPoints": ap_macs_rssis.into_iter()
            .map(|(mac, rssi)| serde_json::json!({ "macAddress": mac.to_string(), "signalStrength": rssi }))
            .collect::<Vec<_>>(),
    });

    let v: serde_json::Value = reqwest::Client::new()
        .post(format!(
            "https://www.googleapis.com/geolocation/v1/geolocate?key={google_api_key}"
        ))
        .json(&body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    tracing::info!("geolocating w/Google API succeeded");

    Ok([
        v["location"]["lat"].to_string(),
        v["location"]["lng"].to_string(),
    ])
}
