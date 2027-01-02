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

use std::fs::{self, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt, fchown};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use tempfile::NamedTempFile;

use super::args::{ProvisionArgs, RegisterArgs};
use super::provision::make_instance;
use crate::http::load_private_key;
use crate::libs::cloud::PublicKey;
use crate::libs::cloud::registration::{fetch_cloud_key, register};
use crate::libs::config::{SettingsContext, check_cloud_url, read_device_settings};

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
    let is_new = args.env_file.is_none() && !env_file.exists();
    if !is_new && args.instance.twin_of.is_some() {
        return Err(format!(
            "'{name}' is there already, so --twin-of would make no twin of it: leave it out, or delete the instance"
        ));
    }
    if is_new {
        make_instance(&ProvisionArgs {
            name: name.to_owned(),
            instance: args.instance.clone(),
        })?;
    }
    register_instance(name, &env_file, &api_url, &token, &cloud_key)?;
    println!("{}", describe_next_step(args, name, &env_file, is_new));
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
    if let Some(env_file) = &args.env_file {
        return env_file.clone();
    }
    let folder = args.instance.folder.as_deref().unwrap_or(SERVICES_FOLDER);
    Path::new(folder).join(name).join("runner.env")
}

/// Registers the runner that has these settings, and writes there where its cloud is and by which key it knows it. The files
/// are ready before the token is used, which works only once
fn register_instance(
    name: &str,
    env_file: &Path,
    api_url: &str,
    token: &str,
    cloud_key: &PublicKey,
) -> Result<(), String> {
    let context = SettingsContext::from_process().map_err(|error| error.to_string())?;
    let settings = read_device_settings(env_file, &context).map_err(|error| error.to_string())?;
    let prefix = &settings.default_prefix;
    if prefix != name {
        return Err(format!(
            "the token is for '{name}', and {} is of '{prefix}'",
            env_file.display()
        ));
    }
    let key = load_private_key(&settings).map_err(|error| error.to_string())?;
    let cloud_pem = cloud_key.to_pem().map_err(|error| error.to_string())?;
    let text = fs::read_to_string(env_file).map_err(|error| describe(env_file, &error))?;

    let key_file = &settings.cloud_public_key_path;
    let new_key = prepare_like(env_file, key_file, &cloud_pem)?;
    let new_settings = prepare_like(env_file, env_file, &set_cloud_url(&text, api_url))?;

    register(api_url, token, &key, cloud_key).map_err(|error| error.to_string())?;

    put_in_place(new_key, key_file)?;
    put_in_place(new_settings, env_file)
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

/// Writes what a file is to be beside it, for those who may read the model: the service is not the user who registers it. It is
/// gone again unless it is put in place
fn prepare_like(model: &Path, path: &Path, text: &str) -> Result<NamedTempFile, String> {
    let prepare = || {
        let model = fs::metadata(model)?;
        let folder = path.parent().filter(|folder| *folder != Path::new(""));
        let mut new = NamedTempFile::new_in(folder.unwrap_or(Path::new(".")))?;
        new.write_all(text.as_bytes())?;
        // By the open file: whoever owns the folder could put a link in the place of its path.
        let file = new.as_file();
        fchown(file, Some(model.uid()), Some(model.gid()))?;
        file.set_permissions(Permissions::from_mode(model.mode()))?;
        Ok(new)
    };
    prepare().map_err(|error| describe(path, &error))
}

/// Replaces a file by what was prepared for it, whole or not at all
fn put_in_place(new: NamedTempFile, path: &Path) -> Result<(), String> {
    let put = new.persist(path);
    put.map(|_| ())
        .map_err(|error| describe(path, &error.error))
}

/// What is left to do, as commands to copy
fn describe_next_step(args: &RegisterArgs, name: &str, env_file: &Path, is_new: bool) -> String {
    let is_service = args.env_file.is_none() && args.instance.folder.is_none();
    let command = match (is_service, is_new) {
        (true, true) => format!("sudo systemctl enable --now qrace-runner@{name}"),
        (true, false) => format!("sudo systemctl restart qrace-runner@{name}"),
        (false, _) => format!(
            "qrace-runner start --host 127.0.0.1 --env-file {}",
            env_file.display()
        ),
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
