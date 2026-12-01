// iot/backend: main.rs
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

#![feature(async_fn_traits)]
#![feature(unboxed_closures)]
#![feature(exact_div)]

mod api;
mod cli;
mod dbmodel;
mod downlink;
mod response;
mod ttn;
mod uplink;
mod util;

//--------------------

use clap::Parser;
use cli::Cli;

fn main() {
    tokio::runtime::Builder::new_multi_thread()
        .enable_io()
        .enable_time()
        .thread_name("soundscape-backend")
        .build()
        .expect("[BUG] failed to initialize tokio runtime.")
        .block_on(async {
            match Cli::parse().execute().await {
                Ok(()) => sysexits::ExitCode::Ok.exit(),
                Err(err) => {
                    eprintln!("{err}");
                    err.exitcode().exit();
                }
            };
        });
}
