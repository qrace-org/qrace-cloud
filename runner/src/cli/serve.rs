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

//! `qrace-runner serve`: the REST API of the devices, in this process

use tracing_subscriber::filter::{LevelFilter, Targets};

use crate::cli::ServeArgs;
use crate::cli::job_keys;
use crate::cli::logs::{parse_level, set_up_logging};
use crate::http::{ACCESS_LOG, CLIENTS_LOG, LINK_LOG, ServeOptions, serve};
use crate::libs::config::Devices;

/// Serves the REST API until the process is told to stop, logging at the first device's
/// LOG_LEVEL
pub fn run(devices: &Devices, args: &ServeArgs) -> Result<(), String> {
    let level = parse_level(&devices.default_device().log_level);
    set_up_logging(filter_logs(level));
    let job_keys = job_keys::read_given()?;
    let options = ServeOptions {
        host: args.api.host.clone(),
        port: args.api.port,
        forwarded_allow_ips: args.api.forwarded_allow_ips.clone(),
        job_keys,
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime
        .block_on(serve(devices, &options))
        .map_err(|error| error.to_string())
}

/// What the API logs: all from the level on, and at any level each request served, each of a
/// client's, and whether the devices are linked to their clouds
fn filter_logs(level: LevelFilter) -> Targets {
    Targets::new()
        .with_default(level)
        .with_target(ACCESS_LOG, LevelFilter::INFO)
        .with_target(CLIENTS_LOG, LevelFilter::INFO)
        .with_target(LINK_LOG, LevelFilter::INFO)
}

#[cfg(test)]
mod tests {
    use tracing::Level;

    use super::*;

    #[test]
    fn links_are_logged_at_any_level() {
        let filter = filter_logs(LevelFilter::ERROR);

        assert!(filter.would_enable(LINK_LOG, &Level::INFO));
        assert!(!filter.would_enable("qrace_runner::http", &Level::WARN));
    }
}
