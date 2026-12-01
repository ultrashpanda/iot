// iot/backend: healthcheck.rs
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
//# - struct: Healthcheck Arguments
//###################
#[derive(clap::Args, Debug)]
pub struct HealthcheckArgs {
    #[arg(long, env = "PORT", default_value_t = 3192)]
    port: u16,
}

//####################
//# - fn: Attempt the Healthcheck
//####################
pub async fn healthcheck(a: HealthcheckArgs) -> Result<(), HealthcheckError> {
    reqwest::Client::new()
        .get(std::format!("http://127.0.0.1:{}/health", a.port))
        .timeout(core::time::Duration::from_secs(2))
        .send()
        .await?;

    Ok(())
}

#[derive(Debug, thiserror::Error)]
pub enum HealthcheckError {
    #[error(transparent)]
    HealthcheckRequestFailed(#[from] reqwest::Error),
}
impl HealthcheckError {
    pub fn exitcode(&self) -> sysexits::ExitCode {
        match self {
            HealthcheckError::HealthcheckRequestFailed(_) => sysexits::ExitCode::Unavailable,
        }
    }
}
