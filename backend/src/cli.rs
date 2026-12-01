// iot/backend: cli.rs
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

mod healthcheck;
mod serve;

//--------------------

use clap::builder::styling::{AnsiColor, Effects, Style, Styles};

//####################
//# - consts
//####################
// Mirror Cargo's color style
// - See https://stackoverflow.com/a/79614957
pub const HEADER: Style = AnsiColor::Green.on_default().effects(Effects::BOLD);
pub const USAGE: Style = AnsiColor::Green.on_default().effects(Effects::BOLD);
pub const LITERAL: Style = AnsiColor::Cyan.on_default().effects(Effects::BOLD);
pub const PLACEHOLDER: Style = AnsiColor::Cyan.on_default();
pub const ERROR: Style = AnsiColor::Red.on_default().effects(Effects::BOLD);
pub const VALID: Style = AnsiColor::Cyan.on_default().effects(Effects::BOLD);
pub const INVALID: Style = AnsiColor::Yellow.on_default().effects(Effects::BOLD);

/// Cargo's color style
/// [source](https://github.com/crate-ci/clap-cargo/blob/master/src/style.rs)
pub const STYLES: Styles = Styles::styled()
    .header(HEADER)
    .usage(USAGE)
    .literal(LITERAL)
    .placeholder(PLACEHOLDER)
    .error(ERROR)
    .valid(VALID)
    .invalid(INVALID);

//####################
//# - enum: Parsed Command Line
//####################
#[derive(clap::Parser, Debug)]
#[command(version)]
#[clap(styles = STYLES)]
pub enum Cli {
    /// Serve the backend.
    #[clap(name = "serve")]
    Serve(serve::ServeArgs),

    /// Check the health of a backend running locally.
    #[clap(name = "healthcheck")]
    Healthcheck(healthcheck::HealthcheckArgs),
}

//####################
//# - CLI Runner
//####################
impl Cli {
    #[tracing::instrument(level = tracing::Level::INFO)]
    pub async fn execute(self) -> Result<(), CliError> {
        match self {
            Cli::Serve(serve_args) => {
                serve::serve(serve_args).await?;
            }
            Cli::Healthcheck(healthcheck_args) => {
                healthcheck::healthcheck(healthcheck_args).await?;
            }
        }
        Ok(())
    }
}

//####################
//# - Errors
//####################
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    #[error(transparent)]
    Serve(#[from] serve::ServeError),
    #[error(transparent)]
    Healthcheck(#[from] healthcheck::HealthcheckError),
}
impl CliError {
    pub fn exitcode(&self) -> sysexits::ExitCode {
        match self {
            Self::Serve(err) => err.exitcode(),
            Self::Healthcheck(err) => err.exitcode(),
        }
    }
}
