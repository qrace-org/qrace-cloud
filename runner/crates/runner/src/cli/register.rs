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

//! `qrace-runner register`: makes this computer the runner of a device of a cloud

use std::fs::{self, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt, chown};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use qrace_runner_cloud::PublicKey;
use qrace_runner_cloud::registration::{fetch_cloud_key, register};
use qrace_runner_config::{SettingsContext, check_cloud_url, read_device_settings};

use super::args::{ProvisionArgs, RegisterArgs};
use super::provision::make_instance;
use crate::http::load_private_key;

/// What every token begins with. The name of the device follows, a dot and the secret
const TOKEN_PREFIX: &str = "qrace_reg_";
/// Where the API of a cloud is, below its address
const API_PATH: &str = "/api/v1";
/// The folder of the instances that are services
const SERVICES_FOLDER: &str = "/etc/qrace-runner";
const CLOUD_URL_SETTING: &str = "QRACE_RUNNER_CLOUD_URL";

/// Registers the runner with its cloud, after making its instance if there is none
pub fn run(args: &RegisterArgs) -> Result<ExitCode, String> {
    let api_url = get_api_url(&args.url)?;
    let token = match &args.token {
        Some(token) => token.clone(),
        None => ask_for_token()?,
    };
    let name = read_device_name(&token)?;
    let cloud_key = fetch_cloud_key(&api_url).map_err(|error| error.to_string())?;
    check_fingerprint(&cloud_key, args.fingerprint.as_deref())?;

    let env_file = find_env_file(args, name);
    let is_new = !env_file.exists();
    if is_new {
        make_instance(&ProvisionArgs {
            name: name.to_owned(),
            instance: args.instance.clone(),
        })?;
    }
    register_instance(&env_file, &api_url, &token, &cloud_key)?;
    println!("{}", describe_next_step(args, name, is_new));
    Ok(ExitCode::SUCCESS)
}

/// The address of the API of the cloud that people reach at an address
fn get_api_url(url: &str) -> Result<String, String> {
    let api_url = format!("{}{API_PATH}", url.trim_end_matches('/'));
    check_cloud_url(&api_url)?;
    Ok(api_url)
}

/// Reads the token from the terminal, where it stays out of the shell's history
fn ask_for_token() -> Result<String, String> {
    eprint!("Token: ");
    let mut token = String::new();
    io::stdin()
        .read_line(&mut token)
        .map_err(|error| format!("cannot read the token: {error}"))?;
    Ok(token.trim().to_owned())
}

/// The name of the device that a token is for
fn read_device_name(token: &str) -> Result<&str, String> {
    let rest = token.strip_prefix(TOKEN_PREFIX);
    let name = rest
        .and_then(|rest| rest.split_once('.'))
        .map(|(name, _)| name);
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
    match name {
        Some(name) if !name.is_empty() && name.chars().all(is_plain) => Ok(name),
        _ => Err(format!("this is no token: one begins with {TOKEN_PREFIX}")),
    }
}

/// Refuses a cloud other than the one that the administrator's fingerprint is of
fn check_fingerprint(key: &PublicKey, expected: Option<&str>) -> Result<(), String> {
    let fingerprint = key.fingerprint().map_err(|error| error.to_string())?;
    match expected {
        Some(expected) if !expected.eq_ignore_ascii_case(&fingerprint) => Err(format!(
            "this is another cloud: its key has the fingerprint {fingerprint}"
        )),
        _ => Ok(()),
    }
}

/// Where the settings of the instance are, whether or not there is one
fn find_env_file(args: &RegisterArgs, name: &str) -> PathBuf {
    let folder = args.instance.folder.as_deref().unwrap_or(SERVICES_FOLDER);
    Path::new(folder).join(name).join("runner.env")
}

/// Registers the runner that has these settings, and writes there where its cloud is and by which key it knows it
fn register_instance(
    env_file: &Path,
    api_url: &str,
    token: &str,
    cloud_key: &PublicKey,
) -> Result<(), String> {
    let context = SettingsContext::from_process().map_err(|error| error.to_string())?;
    let settings = read_device_settings(env_file, &context).map_err(|error| error.to_string())?;
    let key = load_private_key(&settings).map_err(|error| error.to_string())?;
    let cloud_pem = cloud_key.to_pem().map_err(|error| error.to_string())?;
    let text = fs::read_to_string(env_file).map_err(|error| describe(env_file, &error))?;

    register(api_url, token, &key, cloud_key).map_err(|error| error.to_string())?;

    write_like(env_file, &settings.cloud_public_key_path, &cloud_pem)?;
    write_like(env_file, env_file, &set_cloud_url(&text, api_url))
}

/// The settings with the address of the cloud, in place of the one before it or of the comment about it
fn set_cloud_url(settings: &str, api_url: &str) -> String {
    let setting = format!("{CLOUD_URL_SETTING}={api_url}");
    let mut lines = Vec::new();
    let mut is_set = false;
    for line in settings.lines() {
        let name = line.trim_start_matches(['#', ' ']).split('=').next();
        if name != Some(CLOUD_URL_SETTING) {
            lines.push(line);
        } else if !is_set {
            lines.push(&setting);
            is_set = true;
        }
    }
    if !is_set {
        lines.push(&setting);
    }
    lines.join("\n") + "\n"
}

/// Writes a file whole or not at all, for those who may read the model: the service is not the user who registers it
fn write_like(model: &Path, path: &Path, text: &str) -> Result<(), String> {
    let new = path.with_extension("new");
    let write = || {
        let model = fs::metadata(model)?;
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true).mode(0o600);
        options.open(&new)?.write_all(text.as_bytes())?;
        chown(&new, Some(model.uid()), Some(model.gid()))?;
        fs::set_permissions(&new, Permissions::from_mode(model.mode()))?;
        fs::rename(&new, path)
    };
    write().map_err(|error| describe(path, &error))
}

/// What is left to do, as commands to copy
fn describe_next_step(args: &RegisterArgs, name: &str, is_new: bool) -> String {
    let command = match &args.instance.folder {
        Some(folder) => format!(
            "qrace-runner start --host 127.0.0.1 --env-file {}",
            Path::new(folder).join(name).join("runner.env").display()
        ),
        None if is_new => format!("sudo systemctl enable --now qrace-runner@{name}"),
        None => format!("sudo systemctl restart qrace-runner@{name}"),
    };
    format!(
        "qrace-runner: '{name}' is registered at {}. Start it with\n  {command}",
        args.url
    )
}

/// An error of a file, with its path
fn describe(path: &Path, error: &io::Error) -> String {
    format!("{}: {error}", path.display())
}
