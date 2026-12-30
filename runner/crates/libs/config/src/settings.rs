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

//! The settings of each device, from its env file and the env variables
//!
//! Every key is `QRACE_BACKEND_<NAME>`, for the setting `<name>`. In the environment,
//! `QRACE_BACKEND_<PREFIX>_<NAME>`, `<PREFIX>` being default_prefix in upper case with `_` for any
//! character but letters and digits, sets this device's `<name>`, over `QRACE_BACKEND_<NAME>`, which
//! sets every device's, over the env file's `QRACE_BACKEND_<NAME>`. A bare `<NAME>` is not read, and in
//! the env file is an error. An empty value counts as unset.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use chrono::{DateTime, FixedOffset, Utc};
use serde::Serialize;

use crate::{ConfigError, ErrorDetail, Loc, ValidationError, dotenv, lax};

/// The env variables a process reads its settings from
pub type Environment = BTreeMap<String, String>;

const SQLITE_URL_PREFIX: &str = "sqlite:///";
const TITLE: &str = "DeviceSettings";

/// Where settings are read from
#[derive(Debug, Clone)]
pub struct SettingsContext {
    pub environment: Environment,
    /// the folder relative paths are read from
    pub current_dir: PathBuf,
    /// the folder the default files are in, which the settings name where none is given:
    /// that of the executable, or, of one `cargo` built, the checkout it was built in
    pub app_root: PathBuf,
}

/// A value kept out of debug output
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct Secret(String);

/// What recalibrates a device
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Calibrator {
    #[serde(rename = "qrace-tuner")]
    QraceTuner,
    #[serde(rename = "none")]
    None,
}

/// The settings of one device
#[derive(Debug, Clone, Serialize)]
pub struct DeviceSettings {
    pub default_prefix: String,
    pub app_settings: String,
    pub storage_root: PathBuf,
    pub storage_prefix_dirname: Option<String>,
    pub logfile_download_pool_dirname: String,
    pub job_upload_pool_dirname: String,
    pub job_pre_proc_pool_dirname: String,
    /// set by `QRACE_BACKEND_JOB_SUPERVISOR_LOG`
    pub job_supervisor_log_name: String,
    pub job_supervisor_log_max_bytes: i64,
    pub job_supervisor_log_backup_count: i64,
    pub executor_data_dirname: String,
    pub config: PathBuf,
    pub calibration_seed: PathBuf,
    pub calibrator: Calibrator,
    pub calibration_node_config_file: PathBuf,
    pub calibration_device_config_file: PathBuf,
    pub calibration_spi_config_file: PathBuf,
    /// the address of the API of the cloud that shares the device, if one does
    pub cloud_url: Option<String>,
    pub mss_machine_root_url: String,
    pub mss_device_events_endpoint: String,
    pub mss_connection_timeout: f64,
    pub mss_connection_max_attempts: i64,
    pub mss_response_timeout: f64,
    pub mss_max_reconnection_delay: f64,
    pub machine_root_url: String,
    pub port: i64,
    pub mss_public_key_path: PathBuf,
    pub mss_nonce_ttl: f64,
    /// the file of the clients that may use the device without MSS; none takes no client
    pub clients_file: Option<PathBuf>,
    pub jobs_store_ttl: f64,
    pub private_key_file: PathBuf,
    pub private_key_password: Option<Secret>,
    pub hardware_config_file: PathBuf,
    pub instruments_file: PathBuf,
    pub max_time_slot_length: f64,
    pub min_time_slot_length: f64,
    pub max_slots_per_day: i64,
    pub max_idle_time: i64,
    pub max_execution_time: i64,
    pub max_preprocessing_time: i64,
    pub max_postprocessing_time: i64,
    pub max_recalibration_queue_time: i64,
    pub max_execution_queue_time: i64,
    pub max_worker_start_time: i64,
    pub max_worker_wait_time: f64,
    pub default_recalibration_interval: f64,
    pub recalibrations_ttl: f64,
    pub should_recalibrate_at_start: bool,
    pub booking_db_url: String,
    pub jwt_secret: Secret,
    pub jwt_ttl: f64,
    pub cors_origins: Vec<String>,
    pub log_level: String,
    /// stands in for the time now of bookings; none in production
    pub current_date: Option<DateTime<FixedOffset>>,
}

/// The devices a process serves, the first being the default one
#[derive(Debug, Clone)]
pub struct Devices(Vec<DeviceSettings>);

/// A setting's value, or the kind and message of the error that refuses it
type Parsed<T> = Result<T, (&'static str, String)>;

/// The values a device's settings are read from, by precedence
// `'a`: it borrows the process's environment rather than copying it for each device
struct Source<'a> {
    device_env_prefix: Option<String>,
    environment: &'a Environment,
    /// the env variables, by their lower-cased names
    shared: BTreeMap<String, String>,
    /// the env file's values, by their lower-cased keys
    file: BTreeMap<String, String>,
    errors: Vec<ErrorDetail>,
}

impl SettingsContext {
    /// The context of this process: its env variables and folder, and the root of the
    /// default files
    pub fn from_process() -> std::io::Result<Self> {
        let current_dir = std::env::current_dir()?;
        let app_root = get_app_root(&std::env::current_exe()?.canonicalize()?)
            .unwrap_or_else(|| current_dir.clone());
        Ok(Self {
            environment: read_process_environment(),
            current_dir,
            app_root,
        })
    }
}

impl Secret {
    /// The value itself, for where it is used
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    /// Writes that there is a value, not what it is
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(..)")
    }
}

impl DeviceSettings {
    /// Where the device opens its link to its cloud, if it has one
    pub fn cloud_link_endpoint(&self) -> Option<String> {
        let url = self.cloud_url.as_deref()?;
        let device = &self.default_prefix;
        Some(format!("{}/devices/links/{device}", get_websocket_url(url)))
    }

    /// The time now in UTC, or `QRACE_BACKEND_CURRENT_DATE` where set
    pub fn utc_now(&self) -> DateTime<Utc> {
        match self.current_date {
            Some(date) => date.with_timezone(&Utc),
            None => Utc::now(),
        }
    }

    /// The folder the quantum executor keeps its experiments' data in
    pub fn executor_data_dir(&self) -> PathBuf {
        self.device_root().join(&self.executor_data_dirname)
    }

    /// The folder the preprocessed jobs wait in to be executed
    pub fn preprocessed_job_pool(&self) -> PathBuf {
        self.device_root().join(&self.job_pre_proc_pool_dirname)
    }

    /// The lock that starting a device, which migrates its database, holds
    pub fn start_up_lock_file(&self) -> PathBuf {
        self.storage_root.join(".start-up.lock")
    }

    /// The folder whose files name the ports the device's waiting workers listen on
    pub fn wakeups_dir(&self) -> PathBuf {
        self.device_root().join("wakeups")
    }

    /// The folder the uploaded job files are kept in until preprocessed
    pub fn job_upload_pool(&self) -> PathBuf {
        self.prefix_root().join(&self.job_upload_pool_dirname)
    }

    /// The folder the jobs' results files are kept in, for their users to download
    pub fn log_file_pool(&self) -> PathBuf {
        self.prefix_root().join(&self.logfile_download_pool_dirname)
    }

    /// The file the jobs' failures are logged to
    pub fn job_supervisor_log(&self) -> PathBuf {
        self.prefix_root().join(&self.job_supervisor_log_name)
    }

    /// The folder this device shares with those of the same storage prefix
    pub fn prefix_root(&self) -> PathBuf {
        let prefix = self
            .storage_prefix_dirname
            .as_deref()
            .filter(|prefix| !prefix.is_empty())
            .unwrap_or(&self.default_prefix);
        self.storage_root.join(prefix)
    }

    /// The folder of this device's own files
    fn device_root(&self) -> PathBuf {
        self.storage_root.join(&self.default_prefix)
    }
}

impl Devices {
    /// Reads the devices of the env files, or of `.env` where none is given; a later file of
    /// a device named before replaces it
    pub fn load(env_files: &[PathBuf], context: &SettingsContext) -> Result<Self, ConfigError> {
        let mut devices: Vec<DeviceSettings> = Vec::new();
        let none = [PathBuf::from(".env")];
        let env_files = if env_files.is_empty() {
            &none[..]
        } else {
            env_files
        };
        for env_file in env_files {
            let env_file = resolve(&context.current_dir.join(env_file));
            let device = read_device_settings(&env_file, context)?;
            add_or_replace_device(&mut devices, device);
        }
        Ok(Self(devices))
    }

    /// Reads the devices of the env files `QRACE_BACKEND_ENV_FILE` names, separated as in `PATH`, or
    /// of `.env`
    pub fn load_from_environment(context: &SettingsContext) -> Result<Self, ConfigError> {
        let listed = match context.environment.get("QRACE_BACKEND_ENV_FILE") {
            Some(listed) => listed,
            None => ".env",
        };
        let env_files: Vec<PathBuf> = listed.split(':').map(PathBuf::from).collect();
        Self::load(&env_files, context)
    }

    /// The names of the devices, i.e. their default_prefix, the default one first
    pub fn names(&self) -> Vec<&str> {
        self.0
            .iter()
            .map(|device| device.default_prefix.as_str())
            .collect()
    }

    /// The settings of the named device, or else of the default one
    pub fn get(&self, name: Option<&str>) -> Option<&DeviceSettings> {
        match name {
            Some(name) if !name.is_empty() => {
                self.0.iter().find(|device| device.default_prefix == name)
            }
            _ => self.0.first(),
        }
    }

    /// The settings of the default device
    pub fn default_device(&self) -> &DeviceSettings {
        &self.0[0]
    }

    // `impl Iterator`: some iterator over the devices, whose own type callers need not know
    /// The devices, the default one first
    pub fn iter(&self) -> impl Iterator<Item = &DeviceSettings> {
        self.0.iter()
    }
}

/// Reads a device's settings: its own `QRACE_BACKEND_<PREFIX>_<NAME>` env variables over `QRACE_BACKEND_<NAME>`,
/// over the env file's `QRACE_BACKEND_<NAME>`
///
/// Refuses a file with a key without the `QRACE_BACKEND_` prefix, which would be ignored.
pub fn read_device_settings(
    env_file: &Path,
    context: &SettingsContext,
) -> Result<DeviceSettings, ConfigError> {
    let file_values = read_env_file(env_file, &context.environment)?;
    check_keys_are_prefixed(env_file, &file_values)?;
    let default_prefix = find_default_prefix(&file_values, &context.environment);
    let device_env_prefix = default_prefix.map(get_device_env_prefix);
    let source = Source::new(device_env_prefix, &context.environment, &file_values);
    source.read_settings(context)
}

/// The env variables of this process; one that is not Unicode is left out
fn read_process_environment() -> Environment {
    let mut environment = Environment::new();
    for (key, value) in std::env::vars_os() {
        if let (Ok(key), Ok(value)) = (key.into_string(), value.into_string()) {
            environment.insert(key, value);
        }
    }
    environment
}

/// The folder of the default files of an executable: its own, or, of one in a `target`
/// folder of cargo's, the folder holding `target`, where a checkout's files are
fn get_app_root(executable: &Path) -> Option<PathBuf> {
    let folder = executable.parent()?;
    for ancestor in folder.ancestors() {
        if is_target_folder(ancestor)
            && let Some(checkout) = ancestor.parent()
        {
            return Some(checkout.to_path_buf());
        }
    }
    Some(folder.to_path_buf())
}

/// Whether the folder is one that cargo builds into
fn is_target_folder(folder: &Path) -> bool {
    let is_named_target = matches!(folder.file_name(), Some(name) if name == "target");
    is_named_target && folder.join("CACHEDIR.TAG").is_file()
}

/// Puts the device in the place of the one of its name, or after the others
fn add_or_replace_device(devices: &mut Vec<DeviceSettings>, device: DeviceSettings) {
    match devices
        .iter_mut()
        .find(|other| other.default_prefix == device.default_prefix)
    {
        Some(other) => *other = device,
        None => devices.push(device),
    }
}

/// The absolute path with its links followed, as Python's `Path.resolve`, as far as it exists
pub(crate) fn resolve(path: &Path) -> PathBuf {
    if let Ok(resolved) = path.canonicalize() {
        return resolved;
    }
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                result.pop();
            }
            component => {
                result.push(component);
                if let Ok(resolved) = result.canonicalize() {
                    result = resolved;
                }
            }
        }
    }
    result
}

/// The env file's keys and values; none where there is no file
fn read_env_file(
    env_file: &Path,
    environment: &Environment,
) -> Result<Vec<(String, Option<String>)>, ConfigError> {
    if !env_file.is_file() {
        return Ok(Vec::new());
    }
    let text =
        std::fs::read_to_string(env_file).map_err(|error| ConfigError::io(env_file, error))?;
    Ok(dotenv::parse(&text, environment))
}

/// Refuses an env file with a key without the `QRACE_BACKEND_` prefix
fn check_keys_are_prefixed(
    env_file: &Path,
    file_values: &[(String, Option<String>)],
) -> Result<(), ConfigError> {
    let mut bare: Vec<&str> = file_values
        .iter()
        .map(|(key, _)| key.as_str())
        .filter(|key| !key.starts_with("QRACE_BACKEND_"))
        .collect();
    if bare.is_empty() {
        return Ok(());
    }
    bare.sort_unstable();
    Err(ConfigError::Refused(format!(
        "{}: {} must be written QRACE_BACKEND_<NAME>, as only QRACE_BACKEND_ prefixed keys are read",
        env_file.display(),
        bare.join(", ")
    )))
}

/// The device's `default_prefix`, which names it: the environment's, or else the env file's
fn find_default_prefix<'v>(
    file_values: &'v [(String, Option<String>)],
    environment: &'v Environment,
) -> Option<&'v str> {
    // `'v`: the name found is borrowed from one of the two, not copied
    if let Some(prefix) = get_non_empty(environment.get("QRACE_BACKEND_DEFAULT_PREFIX")) {
        return Some(prefix);
    }
    let (_, value) = file_values
        .iter()
        .find(|(key, _)| key == "QRACE_BACKEND_DEFAULT_PREFIX")?;
    get_non_empty(value.as_ref())
}

/// The value, if there is one and it is not empty
fn get_non_empty(value: Option<&String>) -> Option<&str> {
    value.map(String::as_str).filter(|value| !value.is_empty())
}

/// `QRACE_BACKEND_<PREFIX>_`, `<PREFIX>` being the default prefix in upper case with `_` for any
/// character but letters and digits
fn get_device_env_prefix(default_prefix: &str) -> String {
    let prefix: String = default_prefix
        .to_uppercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("QRACE_BACKEND_{prefix}_")
}

impl<'a> Source<'a> {
    /// The values the device of the env prefix is read from
    fn new(
        device_env_prefix: Option<String>,
        environment: &'a Environment,
        file_values: &[(String, Option<String>)],
    ) -> Self {
        let shared = environment.iter().map(|(key, value)| (key, Some(value)));
        let file = file_values.iter().map(|(key, value)| (key, value.as_ref()));
        Self {
            device_env_prefix,
            environment,
            shared: index_by_lowercase_name(shared),
            file: index_by_lowercase_name(file),
            errors: Vec::new(),
        }
    }

    /// Reads every setting, then gives all that are refused together
    fn read_settings(mut self, context: &SettingsContext) -> Result<DeviceSettings, ConfigError> {
        let mut settings = self.read_every_setting(context);
        if !self.errors.is_empty() {
            return Err(ValidationError {
                title: TITLE.to_owned(),
                errors: self.errors,
            }
            .into());
        }
        if let Some(url) = &settings.cloud_url {
            check_cloud_url(url).map_err(|message| ValidationError::value(TITLE, message))?;
        }
        if settings.mss_device_events_endpoint.is_empty() {
            settings.mss_device_events_endpoint = match &settings.cloud_url {
                Some(url) => format!(
                    "{}/devices/ws/{}",
                    get_websocket_url(url),
                    settings.default_prefix
                ),
                None => get_mss_device_events_endpoint(
                    &settings.mss_machine_root_url,
                    &settings.default_prefix,
                )
                .map_err(|message| ValidationError::value(TITLE, message))?,
            };
        }
        if settings.app_settings == "production" {
            settings.current_date = None;
        }
        Ok(settings)
    }

    /// Each setting as it is set, or its default, noting those that are refused
    // one entry a setting: they are read, and their errors listed, in the order written here
    fn read_every_setting(&mut self, context: &SettingsContext) -> DeviceSettings {
        let root = &context.app_root;
        DeviceSettings {
            default_prefix: self.read_required("default_prefix"),
            app_settings: self.read_string("app_settings", "production"),
            storage_root: self.read_path("storage_root", "/tmp".into(), context),
            storage_prefix_dirname: self.get_raw("STORAGE_PREFIX_DIRNAME"),
            logfile_download_pool_dirname: self
                .read_string("logfile_download_pool_dirname", "logfile_download_pool"),
            job_upload_pool_dirname: self.read_string("job_upload_pool_dirname", "job_upload_pool"),
            job_pre_proc_pool_dirname: self
                .read_string("job_pre_proc_pool_dirname", "job_preproc_pool"),
            job_supervisor_log_name: self
                .get_raw("JOB_SUPERVISOR_LOG")
                .unwrap_or_else(|| "job_supervisor.log".to_owned()),
            job_supervisor_log_max_bytes: self
                .read_count("job_supervisor_log_max_bytes", 10 * 1024 * 1024),
            job_supervisor_log_backup_count: self.read_count("job_supervisor_log_backup_count", 5),
            executor_data_dirname: self.read_string("executor_data_dirname", "executor_data"),
            config: self.read_path("config", root.join("backend_config.toml"), context),
            calibration_seed: self.read_path(
                "calibration_seed",
                root.join("calibration.seed.toml"),
                context,
            ),
            calibrator: self.read_calibrator(),
            calibration_node_config_file: self.read_path(
                "calibration_node_config_file",
                root.join("node_config.calib.toml"),
                context,
            ),
            calibration_device_config_file: self.read_path(
                "calibration_device_config_file",
                root.join("device_config.calib.toml"),
                context,
            ),
            calibration_spi_config_file: self.read_path(
                "calibration_spi_config_file",
                root.join("spi_config.calib.toml"),
                context,
            ),
            cloud_url: self
                .get_raw("CLOUD_URL")
                .map(|url| url.trim_end_matches('/').to_owned())
                .filter(|url| !url.is_empty()),
            mss_machine_root_url: self.read_string("mss_machine_root_url", "http://localhost:8002"),
            // made from MSS's URL once every setting is read, where not given
            mss_device_events_endpoint: self
                .get_raw("MSS_DEVICE_EVENTS_ENDPOINT")
                .unwrap_or_default(),
            mss_connection_timeout: self.read_float("mss_connection_timeout", 5.0),
            mss_connection_max_attempts: self.read_int("mss_connection_max_attempts", 5),
            mss_response_timeout: self.read_float("mss_response_timeout", 120.0),
            mss_max_reconnection_delay: self.read_float("mss_max_reconnection_delay", 60.0),
            machine_root_url: self.read_string("machine_root_url", "http://localhost:8010"),
            port: self.read_int("port", 8010),
            mss_public_key_path: self.read_key_file(
                "mss_public_key_path",
                root.join("public-mss-key.pem"),
                context,
                |path| format!("{} does not exist", path.display()),
            ),
            mss_nonce_ttl: self.read_float("mss_nonce_ttl", 300.0),
            clients_file: self
                .get_raw("CLIENTS_FILE")
                .map(|given| resolve_path(&context.current_dir, Path::new(&given))),
            jobs_store_ttl: self.read_float("jobs_store_ttl", 14.0 * 86_400.0),
            private_key_file: self.read_key_file(
                "private_key_file",
                root.join("private-backend-key.pem"),
                context,
                |path| format!("private key file '{}' does not exist", path.display()),
            ),
            private_key_password: self.get_raw("PRIVATE_KEY_PASSWORD").map(Secret),
            hardware_config_file: self.read_path(
                "hardware_config_file",
                root.join("hardware-config.json"),
                context,
            ),
            instruments_file: self.read_path(
                "instruments_file",
                root.join("instruments.yml"),
                context,
            ),
            max_time_slot_length: self.read_limit("max_time_slot_length", 6.0 * 3600.0),
            min_time_slot_length: self.read_limit("min_time_slot_length", 120.0),
            max_slots_per_day: self.read_int_limit("max_slots_per_day", 1),
            max_idle_time: self.read_int_limit("max_idle_time", 900),
            max_execution_time: self.read_int_limit("max_execution_time", 600),
            max_preprocessing_time: self.read_int_limit("max_preprocessing_time", 300),
            max_postprocessing_time: self.read_int_limit("max_postprocessing_time", 180),
            max_recalibration_queue_time: self.read_int_limit("max_recalibration_queue_time", 5400),
            max_execution_queue_time: self.read_int_limit("max_execution_queue_time", 86_400),
            max_worker_start_time: self.read_int_limit("max_worker_start_time", 600),
            max_worker_wait_time: self.read_worker_wait_time(),
            default_recalibration_interval: self
                .read_float("default_recalibration_interval", 86_400.0),
            recalibrations_ttl: self.read_float("recalibrations_ttl", 14.0 * 86_400.0),
            should_recalibrate_at_start: self.read_bool("should_recalibrate_at_start", false),
            booking_db_url: resolve_sqlite_path(
                self.read_string("booking_db_url", "sqlite:///booking_db.db"),
                &context.current_dir,
            ),
            jwt_secret: Secret(self.read_required("jwt_secret")),
            jwt_ttl: self.read_limit("jwt_ttl", 900.0),
            cors_origins: self.read_cors_origins(),
            log_level: self.read_string("log_level", "ERROR").trim().to_uppercase(),
            current_date: self.read_current_date(),
        }
    }

    /// The setting's value as written, from where it takes precedence; none if unset
    fn get_raw(&self, name: &str) -> Option<String> {
        let key = format!("qrace_backend_{}", name.to_lowercase());
        if let Some(value) = self.get_device_value(name) {
            return Some(value);
        }
        self.shared
            .get(&key)
            .or_else(|| self.file.get(&key))
            .cloned()
    }

    /// The device's own env variable of the name
    fn get_device_value(&self, name: &str) -> Option<String> {
        let prefix = self.device_env_prefix.as_ref()?;
        let value = self.environment.get(&format!("{prefix}{name}"));
        get_non_empty(value).map(str::to_owned)
    }

    /// A text setting, or its default
    fn read_string(&mut self, field: &str, default: &str) -> String {
        self.get_raw(&field.to_uppercase())
            .unwrap_or_else(|| default.to_owned())
    }

    /// A text setting that has no default
    fn read_required(&mut self, field: &str) -> String {
        self.get_raw(&field.to_uppercase()).unwrap_or_else(|| {
            self.note_error(field, "missing", "Field required".to_owned(), None);
            String::new()
        })
    }

    /// A number setting, or its default
    fn read_float(&mut self, field: &str, default: f64) -> f64 {
        self.parse_setting(field, &field.to_uppercase(), |raw| {
            lax::parse_float(raw).ok_or_else(|| {
                (
                    "float_parsing",
                    "Input should be a valid number, unable to parse string as a number".to_owned(),
                )
            })
        })
        .unwrap_or(default)
    }

    /// A limit, a negative one of which is none at all
    fn read_limit(&mut self, field: &str, default: f64) -> f64 {
        let value = self.read_float(field, default);
        if value > 0.0 { value } else { 0.0 }
    }

    /// A whole number setting, or its default
    fn read_int(&mut self, field: &str, default: i64) -> i64 {
        self.parse_setting(field, &field.to_uppercase(), |raw| {
            lax::parse_int(raw).ok_or_else(|| {
                (
                    "int_parsing",
                    "Input should be a valid integer, unable to parse string as an integer"
                        .to_owned(),
                )
            })
        })
        .unwrap_or(default)
    }

    /// A whole number limit, a negative one of which is none at all
    fn read_int_limit(&mut self, field: &str, default: i64) -> i64 {
        self.read_int(field, default).max(0)
    }

    /// An int that may not be negative
    fn read_count(&mut self, field: &str, default: i64) -> i64 {
        let value = self.read_int(field, default);
        if value < 0 {
            let raw = self.get_raw(&field.to_uppercase());
            self.note_error(
                field,
                "greater_than_equal",
                "Input should be greater than or equal to 0".to_owned(),
                raw.as_deref(),
            );
        }
        value
    }

    /// A yes or no setting, or its default
    fn read_bool(&mut self, field: &str, default: bool) -> bool {
        self.parse_setting(field, &field.to_uppercase(), |raw| {
            lax::parse_bool(raw).ok_or_else(|| {
                (
                    "bool_parsing",
                    "Input should be a valid boolean, unable to interpret input".to_owned(),
                )
            })
        })
        .unwrap_or(default)
    }

    /// A path setting, or its default, from the current folder
    fn read_path(&mut self, field: &str, default: PathBuf, context: &SettingsContext) -> PathBuf {
        let path = match self.get_raw(&field.to_uppercase()) {
            Some(given) => PathBuf::from(given),
            None => default,
        };
        resolve_path(&context.current_dir, &path)
    }

    /// The path of a file that must exist
    fn read_key_file(
        &mut self,
        field: &str,
        default: PathBuf,
        context: &SettingsContext,
        message: impl FnOnce(&Path) -> String,
    ) -> PathBuf {
        let given = self.get_raw(&field.to_uppercase());
        let path = match &given {
            Some(given) => PathBuf::from(given),
            None => default,
        };
        let path = resolve(&context.current_dir.join(path));
        if !path.exists() {
            let msg = format!("Value error, {}", message(&path));
            self.note_error(field, "value_error", msg, given.as_deref());
        }
        path
    }

    /// What recalibrates the device
    fn read_calibrator(&mut self) -> Calibrator {
        self.parse_setting("calibrator", "CALIBRATOR", |raw| match raw {
            "qrace-tuner" => Ok(Calibrator::QraceTuner),
            "none" => Ok(Calibrator::None),
            _ => Err((
                "literal_error",
                "Input should be 'qrace-tuner' or 'none'".to_owned(),
            )),
        })
        .unwrap_or(Calibrator::QraceTuner)
    }

    /// The seconds a worker waits at most, which must be above 0
    fn read_worker_wait_time(&mut self) -> f64 {
        let seconds = self.read_float("max_worker_wait_time", 5.0);
        if seconds.is_nan() || seconds <= 0.0 {
            let raw = self.get_raw("MAX_WORKER_WAIT_TIME");
            self.note_error(
                "max_worker_wait_time",
                "greater_than",
                "Input should be greater than 0".to_owned(),
                raw.as_deref(),
            );
        }
        seconds
    }

    /// The origins listed, separated by commas
    fn read_cors_origins(&mut self) -> Vec<String> {
        let mut cors_origins = Vec::new();
        for origin in self.get_raw("CORS_ORIGINS").unwrap_or_default().split(',') {
            let origin = origin.trim();
            if !origin.is_empty() {
                cors_origins.push(origin.to_owned());
            }
        }
        cors_origins
    }

    /// The date that stands in for now, if one is set
    fn read_current_date(&mut self) -> Option<DateTime<FixedOffset>> {
        self.parse_setting("current_date", "CURRENT_DATE", |raw| {
            lax::parse_datetime(raw).map_err(|reason| {
                (
                    "datetime_from_date_parsing",
                    format!("Input should be a valid datetime or date, {reason}"),
                )
            })
        })
    }

    /// The setting read with `parse`, noting what it refuses; none if unset or refused
    // `T` is whatever the setting is read as, and `FnOnce` a parser that is called once
    fn parse_setting<T>(
        &mut self,
        field: &str,
        name: &str,
        parse: impl FnOnce(&str) -> Parsed<T>,
    ) -> Option<T> {
        let raw = self.get_raw(name)?;
        match parse(&raw) {
            Ok(value) => Some(value),
            Err((kind, msg)) => {
                self.note_error(field, kind, msg, Some(&raw));
                None
            }
        }
    }

    /// Notes that a setting is refused
    fn note_error(&mut self, field: &str, kind: &'static str, msg: String, input: Option<&str>) {
        self.errors.push(ErrorDetail {
            kind,
            loc: vec![Loc::from(field)],
            msg,
            input: input.map(|input| input.into()),
        });
    }
}

/// The values that are not empty, by their keys in lower case
// generic over the iterator, as the environment and the env file keep their values differently
fn index_by_lowercase_name<'v>(
    values: impl Iterator<Item = (&'v String, Option<&'v String>)>,
) -> BTreeMap<String, String> {
    let mut by_name = BTreeMap::new();
    for (key, value) in values {
        if let Some(value) = get_non_empty(value) {
            by_name.insert(key.to_lowercase(), value.to_owned());
        }
    }
    by_name
}

/// The path from the folder, as Python's `Path.absolute` writes it: without `.` steps and
/// repeated separators
fn resolve_path(folder: &Path, path: &Path) -> PathBuf {
    folder
        .join(path)
        .components()
        .filter(|component| *component != Component::CurDir)
        .collect()
}

/// The URL with a relative path of an SQLite database made absolute
fn resolve_sqlite_path(url: String, folder: &Path) -> String {
    match url.strip_prefix(SQLITE_URL_PREFIX) {
        Some(path) if !matches!(path, "" | ":memory:") && !Path::new(path).is_absolute() => {
            format!(
                "{SQLITE_URL_PREFIX}{}",
                resolve_path(folder, Path::new(path)).display()
            )
        }
        _ => url,
    }
}

/// Refuses a cloud whose requests could be read or changed on the way, but for one on this machine
fn check_cloud_url(url: &str) -> Result<(), String> {
    let (scheme, rest) = split_scheme(url);
    let (host, _) = split_netloc(rest);
    let is_own_machine = matches!(host, "localhost" | "127.0.0.1" | "::1");
    if !host.is_empty() && (scheme == "https" || (scheme == "http" && is_own_machine)) {
        return Ok(());
    }
    Err(format!(
        "CLOUD_URL is '{url}': it begins with https://, as in https://cloud.example.com/api/v1"
    ))
}

/// The address of a server's websockets
fn get_websocket_url(url: &str) -> String {
    // "https" becomes "wss", and "http" "ws"
    let (_, rest) = split_scheme(url);
    let is_secure = url.to_lowercase().starts_with("https:");
    format!("{}:{rest}", if is_secure { "wss" } else { "ws" })
}

/// MSS's websocket for a device's events, at the host of MSS's URL, as Python's `urlsplit`
/// reads it
fn get_mss_device_events_endpoint(root_url: &str, default_prefix: &str) -> Result<String, String> {
    let (scheme, rest) = split_scheme(root_url);
    let (host, port) = split_netloc(rest);
    let port = parse_port(port)?;
    let scheme = if matches!(scheme.as_str(), "https" | "wss") {
        "wss"
    } else {
        "ws"
    };
    let host = if host.is_empty() {
        "None".to_owned()
    } else {
        host.to_lowercase()
    };
    let port = match port {
        Some(port) => format!(":{port}"),
        None => String::new(),
    };
    Ok(format!(
        "{scheme}://{host}{port}/devices/ws/{default_prefix}"
    ))
}

/// A URL's scheme, in lower case, and what follows it; no scheme where it has none
fn split_scheme(url: &str) -> (String, &str) {
    let is_scheme = |text: &str| {
        text.starts_with(|c: char| c.is_ascii_alphabetic())
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    };
    match url.split_once(':') {
        Some((scheme, rest)) if is_scheme(scheme) => (scheme.to_lowercase(), rest),
        _ => (String::new(), url),
    }
}

/// The host and port, as written, of what follows a URL's scheme: those between `//` and
/// the path, query or fragment, without any user and password
fn split_netloc(rest: &str) -> (&str, &str) {
    let netloc = match rest.strip_prefix("//") {
        Some(rest) => &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())],
        None => "",
    };
    let host_and_port = match netloc.rsplit_once('@') {
        Some((_user, host_and_port)) => host_and_port,
        None => netloc,
    };
    // an IPv6 host is written in brackets
    let Some(bracketed) = host_and_port.strip_prefix('[') else {
        return host_and_port.split_once(':').unwrap_or((host_and_port, ""));
    };
    let (host, after) = bracketed.split_once(']').unwrap_or((bracketed, ""));
    let (_, port) = after.split_once(':').unwrap_or((after, ""));
    (host, port)
}

/// The port number; none for no port, or port 0
fn parse_port(port: &str) -> Result<Option<u16>, String> {
    if port.is_empty() {
        return Ok(None);
    }
    if !port.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!(
            "Port could not be cast to integer value as '{port}'"
        ));
    }
    let number: u16 = port
        .parse()
        .map_err(|_| "Port out of range 0-65535".to_owned())?;
    Ok((number != 0).then_some(number))
}

#[cfg(test)]
mod app_root_tests {
    use super::*;

    #[test]
    fn a_cargo_build_reads_the_checkouts_files_and_an_installed_binary_those_beside_it() {
        let folder = tempfile::tempdir().expect("a folder");
        let target = folder.path().join("target");
        std::fs::create_dir_all(target.join("release")).expect("folders");
        std::fs::write(target.join("CACHEDIR.TAG"), "").expect("a tag");

        let built = get_app_root(&target.join("release/qrace-backend"));
        let installed = get_app_root(Path::new("/usr/lib/qrace-backend/qrace-backend"));

        assert_eq!(built.as_deref(), Some(folder.path()));
        assert_eq!(
            installed.as_deref(),
            Some(Path::new("/usr/lib/qrace-backend"))
        );
    }
}
