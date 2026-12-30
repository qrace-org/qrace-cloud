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
//! The native module of qrace-cloud's Python wrapper, whose arguments and answers are the text of JSON. The package's
//! Python turns them into its own values.

mod error;

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Mutex;

use pyo3::prelude::*;
use qrace_cloud::{Config, TokenScope, blocking};
use qrace_cloud_client::{Client, ErrorKind};
use serde_json::Value;

use crate::error::{get_start_kind, get_token_kind, make_error, to_py_err};

/// A client that asks a cloud.
#[pyclass(frozen, name = "Client", module = "qrace.cloud._native")]
struct PyClient(Client);

#[pymethods]
impl PyClient {
    /// Makes ready to ask the cloud at an address.
    #[new]
    fn connect(py: Python<'_>, url: &str, token: Option<&str>) -> PyResult<Self> {
        Client::connect(url, token)
            .map(Self)
            .map_err(|error| to_py_err(py, &error))
    }

    /// Asks for an operation, and gives the text of what the cloud answers.
    fn call(&self, py: Python<'_>, operation: &str, arguments: &str) -> PyResult<String> {
        let arguments = read_arguments(py, arguments)?;
        // Other threads of Python go on meanwhile.
        py.detach(|| self.0.call_json(operation, &arguments))
            .map_err(|error| to_py_err(py, &error))
    }

    /// Asks for an operation, and writes what the cloud gives into a file.
    fn download(
        &self,
        py: Python<'_>,
        operation: &str,
        arguments: &str,
        file: PathBuf,
    ) -> PyResult<()> {
        let arguments = read_arguments(py, arguments)?;
        py.detach(|| self.0.download(operation, &arguments, &file))
            .map_err(|error| to_py_err(py, &error))
    }
}

/// A cloud on threads of its own, until it is stopped.
#[pyclass(frozen, module = "qrace.cloud._native")]
struct Server {
    #[pyo3(get)]
    url: String,
    server: Mutex<Option<blocking::CloudServer>>,
}

#[pymethods]
impl Server {
    /// Starts a cloud from the text of its configuration.
    #[new]
    fn start(py: Python<'_>, config: &str) -> PyResult<Self> {
        let config = read_config(py, config)?;
        let server = py
            .detach(|| blocking::CloudServer::start(config))
            .map_err(|error| make_error(py, get_start_kind(&error), &error.to_string()))?;
        Ok(Self {
            url: server.url().to_owned(),
            server: Mutex::new(Some(server)),
        })
    }

    /// Stops it once it has answered what it has begun. Doing so twice is no error.
    fn stop(&self, py: Python<'_>) {
        py.detach(|| {
            // Nothing panics while it is locked. What is taken out is dropped, which stops it.
            if let Ok(mut server) = self.server.lock() {
                server.take();
            }
        });
    }
}

/// Makes a token of a user of the cloud with this configuration.
#[pyfunction]
fn create_token(
    py: Python<'_>,
    config: &str,
    email: &str,
    is_for_everything: bool,
    days: u32,
) -> PyResult<String> {
    let config = read_config(py, config)?;
    let scope = match is_for_everything {
        true => TokenScope::Everything,
        false => TokenScope::OwnProject,
    };
    py.detach(|| blocking::create_token(&config, email, scope, days))
        .map_err(|error| make_error(py, get_token_kind(&error), &error.to_string()))
}

/// The operations of a cloud, as the text of JSON.
#[pyfunction]
fn list_operations() -> String {
    serde_json::json!(qrace_cloud_client::list_operations()).to_string()
}

/// Does what a command line says, and gives the status to exit with.
#[pyfunction]
fn run_program(py: Python<'_>, arguments: Vec<OsString>) -> u8 {
    py.detach(|| qrace_cloud::program::run(arguments))
}

/// Reads the arguments of an operation.
fn read_arguments(py: Python<'_>, arguments: &str) -> PyResult<Value> {
    serde_json::from_str(arguments).map_err(|error| {
        let message = format!("the arguments are no JSON: {error}");
        make_error(py, ErrorKind::InvalidInput, &message)
    })
}

/// Reads the text of a configuration.
fn read_config(py: Python<'_>, config: &str) -> PyResult<Config> {
    Config::parse(config)
        .map_err(|error| make_error(py, ErrorKind::InvalidInput, &error.to_string()))
}

/// The module.
#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyClient>()?;
    module.add_class::<Server>()?;
    module.add_function(wrap_pyfunction!(create_token, module)?)?;
    module.add_function(wrap_pyfunction!(list_operations, module)?)?;
    module.add_function(wrap_pyfunction!(run_program, module)?)
}
