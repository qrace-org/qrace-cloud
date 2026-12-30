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

//! The jobs' log files

use qrace_backend_validation::json::Json;
use qrace_backend_validation::values::Detail;

use crate::http::device::Device;
use crate::http::middleware::auth::{
    get_accessible_job, is_from_client, verify_client, verify_job_claims,
};
use crate::http::reply::{ApiError, Reply, file, not_found};
use crate::http::request::Request;
use crate::http::router::{Route, routes};

pub(super) const ROUTES: &[Route] = routes![
    GET "/logfiles/{logfile_id}" => download(device, request, logfile_id),
];

/// The log file of a job, for the client's user it is of, or whoever holds the job's token
async fn download(device: &Device, request: &Request, logfile_id: &str) -> Result<Reply, ApiError> {
    if is_from_client(request) {
        let (_, user_id) = verify_client(device, request).await?;
        get_accessible_job(device, logfile_id, &user_id, false).await?;
    } else {
        verify_job_claims(device, request, logfile_id, true).await?;
    }
    let id = parse_logfile_id(logfile_id)?;
    let path = device.settings.log_file_pool().join(format!("{id}.npz"));
    if tokio::fs::try_exists(&path).await? {
        return file::respond(&path, request).await;
    }
    Err(not_found(format!("logfile {id} not found")))
}

/// The id in the path, which must be a UUID
fn parse_logfile_id(logfile_id: &str) -> Result<uuid::Uuid, ApiError> {
    uuid::Uuid::try_parse(logfile_id).map_err(|error| {
        let detail = Detail::new(
            "uuid_parsing",
            &["path", "logfile_id"],
            format!("Input should be a valid UUID, {error}"),
            Json::Str(logfile_id.to_owned()),
        );
        ApiError::Validation(vec![
            detail.with_context("error", Json::Str(error.to_string())),
        ])
    })
}
