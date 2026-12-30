// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! `qrace-backend serve`: the REST API of the devices, in this process

use qrace_backend_config::Devices;
use tracing_subscriber::filter::{LevelFilter, Targets};

use crate::cli::ServeArgs;
use crate::cli::logs::{parse_level, set_up_logging};
use crate::http::{CLIENTS_LOG, ServeOptions, serve};

/// Serves the REST API until the process is told to stop, logging at the first device's
/// LOG_LEVEL
pub fn run(devices: &Devices, args: &ServeArgs) -> Result<(), String> {
    // and each request served, and each of a client's, whatever the level
    let filter = Targets::new()
        .with_default(parse_level(&devices.default_device().log_level))
        .with_target("uvicorn.access", LevelFilter::INFO)
        .with_target(CLIENTS_LOG, LevelFilter::INFO);
    set_up_logging(filter);
    let options = ServeOptions {
        host: args.api.host.clone(),
        port: args.api.port,
        forwarded_allow_ips: args.api.forwarded_allow_ips.clone(),
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime
        .block_on(serve(devices, &options))
        .map_err(|error| error.to_string())
}
