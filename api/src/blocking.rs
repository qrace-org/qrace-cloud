// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.
//! A cloud for a program that is not asynchronous: it runs on threads of its own.

use std::time::Duration;

use tokio::runtime::Runtime;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::config::Config;
use crate::http::{Cloud, StartError};
use crate::operator::{TokenError, TokenScope};

/// How long a cloud may take to answer what it has begun, once it is told to stop.
const STOP_TIME: Duration = Duration::from_secs(10);

/// A cloud that is served from when it is started until this is dropped.
#[derive(Debug)]
pub struct CloudServer {
    url: String,
    // An option, as stopping takes them out.
    parts: Option<Parts>,
}

/// What a cloud runs on.
#[derive(Debug)]
struct Parts {
    runtime: Runtime,
    stop: oneshot::Sender<()>,
    serving: JoinHandle<Result<(), StartError>>,
}

impl CloudServer {
    /// Starts a cloud, which can be asked at once.
    ///
    /// # Errors
    ///
    /// Fails if its database, its files or its address cannot be used.
    pub fn start(config: Config) -> Result<Self, StartError> {
        let url = config.server.url.as_str().trim_end_matches('/').to_owned();
        let runtime = Runtime::new().map_err(StartError::Threads)?;
        let (cloud, listener) = runtime.block_on(async {
            let cloud = Cloud::start(config).await?;
            let listener = cloud.listen().await?;
            Ok::<_, StartError>((cloud, listener))
        })?;
        let (stop, stopped) = oneshot::channel();
        let stopped = async {
            let _ = stopped.await;
        };
        let serving = runtime.spawn(cloud.serve_on(listener, stopped));
        let parts = Some(Parts {
            runtime,
            stop,
            serving,
        });
        Ok(Self { url, parts })
    }

    /// The address of the cloud, as its configuration has it.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }
}

impl Drop for CloudServer {
    /// Stops the cloud once it has answered what it has begun, or 10 seconds are over.
    fn drop(&mut self) {
        let Some(parts) = self.parts.take() else {
            return;
        };
        // It fails if the cloud has stopped by itself.
        let _ = parts.stop.send(());
        let serving = async { tokio::time::timeout(STOP_TIME, parts.serving).await };
        let _ = parts.runtime.block_on(serving);
        parts.runtime.shutdown_background();
    }
}

/// Makes a token of a user as [`create_token`](crate::create_token) does.
///
/// # Errors
///
/// Fails as [`create_token`](crate::create_token) does.
pub fn create_token(
    config: &Config,
    email: &str,
    scope: TokenScope,
    days: u32,
) -> Result<String, TokenError> {
    let runtime = Runtime::new().map_err(TokenError::Threads)?;
    runtime.block_on(crate::create_token(config, email, scope, days))
}
