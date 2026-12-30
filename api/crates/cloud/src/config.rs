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

//! What a cloud is told when it starts.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};

use qrace_cloud_accounts::login::ProviderConfig;
use qrace_cloud_devices::DeviceConfig;
use qrace_cloud_notices::MailConfig;
use serde::{Deserialize, Serialize};
use url::{Host, Url};
use utoipa::ToSchema;

/// How a cloud is set up, as its file `cloud.toml` says.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub server: Server,
    pub database: Database,
    /// The providers that people sign in with. Without one, nobody can.
    #[serde(default)]
    pub logins: Vec<ProviderConfig>,
    /// The devices whose runners may connect to it.
    #[serde(default)]
    pub devices: Vec<DeviceConfig>,
    #[serde(default)]
    pub accounts: Accounts,
    #[serde(default)]
    pub limits: Limits,
    #[serde(default)]
    pub privacy: Privacy,
    #[serde(default)]
    pub retention: Retention,
    /// The server that sends its mail. Without one it sends none.
    pub mail: Option<MailConfig>,
}

/// Where a cloud is reached.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Server {
    /// The address and port it listens on.
    #[serde(default = "get_default_address")]
    pub address: SocketAddr,
    /// The address people type, as `https://cloud.example.com`.
    pub url: Url,
    /// The proxies in front of it, which are believed when they say whom a request is from.
    #[serde(default)]
    pub trusted_proxies: Vec<IpAddr>,
    /// The folder of the web pages it serves beside the API, if any.
    pub pages: Option<PathBuf>,
    /// The folder of what it keeps beside the database: its private key, which it makes, and the files of the jobs.
    #[serde(default = "get_default_folder")]
    pub folder: PathBuf,
}

/// Where a cloud keeps what it knows.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Database {
    /// `sqlite://<file>`, or `postgresql://<user>:<password>@<host>/<name>`.
    pub url: String,
}

/// What users get, and who has every right.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Accounts {
    /// The emails of those who may do everything. Taking one out takes the right from no one: an administrator does that.
    pub admins: Vec<String>,
    /// The seconds on the devices that a new user gets, in a project of their own.
    pub qpu_seconds: f64,
    /// The seconds left of which the owner of a project is told that it has little time.
    pub low_qpu_seconds: f64,
    /// How long a browser stays signed in, in hours.
    pub session_hours: u32,
    /// The longest that a token may live, in days.
    pub max_token_days: u32,
}

/// How much one may ask of a cloud.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Limits {
    /// The requests a minute from one address, or from one network with IPv6.
    pub requests_per_minute: u32,
    /// The largest body of a request, in bytes, but for the file of a job.
    pub max_body_bytes: usize,
    /// The largest file of a job, in bytes.
    pub max_job_bytes: usize,
    /// The largest file of what a job measured, in bytes. The cloud keeps none that is larger.
    pub max_data_bytes: usize,
    /// How long a request may take, in seconds, but for one that sends or gets a file.
    pub request_seconds: u64,
    /// How long one that sends or gets a file may take, in seconds.
    pub file_seconds: u64,
    /// The jobs of a project that may wait or run at once.
    pub open_jobs_per_project: u32,
    /// What the files of a project's jobs may have together, in bytes. One that has more gets no further job until some are
    /// deleted.
    pub max_project_bytes: i64,
    /// How far ahead a device can be booked, in days.
    pub max_booking_days: u32,
}

/// Who is responsible for what the cloud holds about people. The law of many countries has them told.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Privacy {
    /// Who runs the cloud, such as `The Lab, 1 Street, Town`.
    pub controller: Option<String>,
    /// Whom to ask about it, such as an email.
    pub contact: Option<String>,
    /// Where a policy of their own for the cloud is, instead of the page of the cloud.
    pub policy_url: Option<Url>,
    pub legal_basis: LegalBasis,
    /// Who else gets any of it, such as the company that sends the mail.
    pub recipients: Option<String>,
    /// Where it goes outside the EU and the EEA.
    pub transfers: Option<String>,
    /// Whom to complain to, such as `Integritetsskyddsmyndigheten, imy.se`.
    pub authority: Option<String>,
    /// How many days the log is kept, which is not up to the cloud but to the machine that it runs on.
    pub log_days: Option<u32>,
}

/// What of the law lets the cloud use data about people, for each purpose, such as `Contract, Article 6(1)(b) GDPR`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields, default)]
pub struct LegalBasis {
    /// To run jobs, and to manage accounts, projects, bookings and time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    /// To keep the cloud secure, and to find faults.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub security: Option<String>,
    /// For statistics on the use of the devices.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statistics: Option<String>,
}

/// How many days the cloud keeps things. What has no number is kept until someone deletes it.
#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields, default)]
pub struct Retention {
    /// An account that nobody uses, with its jobs. Not that of an administrator.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unused_account_days: Option<u32>,
    /// How long before that its user is told.
    pub warning_days: u32,
    /// A job that has ended, with what it measured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job_days: Option<u32>,
    /// A request that is decided.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_days: Option<u32>,
    /// A notice.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice_days: Option<u32>,
    /// The line that says who changed something.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audit_days: Option<u32>,
}

/// Why a configuration cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{0} cannot be read: {1}")]
    Unreadable(PathBuf, std::io::Error),
    #[error("{0}")]
    Invalid(#[from] toml::de::Error),
    #[error(
        "server.url is {0}, without https, so passwords and results could be read on the way: \
         let server.address be one of this machine only, or put a proxy with a certificate in front and name its URL"
    )]
    Unencrypted(Url),
    #[error(
        "retention: a user is told {0} days before, so an account, and a notice, is kept for longer"
    )]
    TooShort(u32),
    #[error(
        "retention.unused_account_days needs [mail]: who does not come sees on no page that their account will be deleted"
    )]
    Untold,
}

impl Config {
    /// Reads a file.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read, or as [`Config::parse`] does.
    pub fn read(file: &Path) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(file)
            .map_err(|error| ConfigError::Unreadable(file.to_owned(), error))?;
        Self::parse(&text)
    }

    /// Reads the text of a file.
    ///
    /// # Errors
    ///
    /// Fails if a setting is unknown, missing or of another kind, if the cloud would serve others without encryption, or if it
    /// would delete an account before its user was told.
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let config: Self = toml::from_str(text)?;
        let server = &config.server;
        if server.url.scheme() != "https" && !server.address.ip().is_loopback() {
            return Err(ConfigError::Unencrypted(server.url.clone()));
        }
        let retention = &config.retention;
        let warning_days = retention.warning_days;
        let is_too_short = |days: Option<u32>| days.is_some_and(|days| days <= warning_days);
        if retention.unused_account_days.is_some()
            && (is_too_short(retention.unused_account_days) || is_too_short(retention.notice_days))
        {
            return Err(ConfigError::TooShort(warning_days));
        }
        if retention.unused_account_days.is_some() && config.mail.is_none() {
            return Err(ConfigError::Untold);
        }
        Ok(config)
    }
}

impl Privacy {
    /// The settings that the policy needs and that are not there. An operator with a policy of their own needs none.
    pub(crate) fn list_missing(&self) -> Vec<&'static str> {
        if self.policy_url.is_some() {
            return Vec::new();
        }
        let basis = &self.legal_basis;
        [
            ("controller", self.controller.is_some()),
            ("contact", self.contact.is_some()),
            ("legal_basis.service", basis.service.is_some()),
            ("legal_basis.security", basis.security.is_some()),
            ("legal_basis.statistics", basis.statistics.is_some()),
            ("recipients", self.recipients.is_some()),
            ("transfers", self.transfers.is_some()),
            ("authority", self.authority.is_some()),
            ("log_days", self.log_days.is_some()),
        ]
        .into_iter()
        .filter_map(|(name, is_set)| (!is_set).then_some(name))
        .collect()
    }
}

impl Server {
    /// Whether it is for its own machine alone: it listens there only, people reach it there, and no proxy is in front.
    pub(crate) fn is_for_own_machine(&self) -> bool {
        let is_reached_here = match self.url.host() {
            Some(Host::Domain(name)) => name == "localhost",
            Some(Host::Ipv4(address)) => address.is_loopback(),
            Some(Host::Ipv6(address)) => address.is_loopback(),
            None => false,
        };
        is_reached_here && self.address.ip().is_loopback() && self.trusted_proxies.is_empty()
    }
}

impl Default for Accounts {
    fn default() -> Self {
        Self {
            admins: Vec::new(),
            qpu_seconds: 0.0,
            low_qpu_seconds: 60.0,
            session_hours: 24 * 7,
            max_token_days: 365,
        }
    }
}

impl Default for Retention {
    fn default() -> Self {
        Self {
            unused_account_days: None,
            warning_days: 30,
            job_days: None,
            request_days: Some(365),
            notice_days: Some(90),
            audit_days: Some(365),
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            requests_per_minute: 600,
            max_body_bytes: 1024 * 1024,
            max_job_bytes: 32 * 1024 * 1024,
            max_data_bytes: 1024 * 1024 * 1024,
            request_seconds: 60,
            file_seconds: 600,
            open_jobs_per_project: 100,
            max_project_bytes: 10 * 1024 * 1024 * 1024,
            max_booking_days: 30,
        }
    }
}

/// The folder of the cloud's files, if none is named.
fn get_default_folder() -> PathBuf {
    PathBuf::from("qrace-cloud")
}

/// Where the cloud listens, if nothing else is said: on this computer only.
fn get_default_address() -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, 8012))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(server: &str) -> Result<Config, ConfigError> {
        Config::parse(&format!(
            "[server]\n{server}\n[database]\nurl = \"sqlite://cloud.db\""
        ))
    }

    #[test]
    fn a_cloud_without_https_serves_its_own_machine_only() {
        let own = parse("url = \"http://127.0.0.1:8012\"");
        let others = parse("url = \"http://cloud.example.com\"\naddress = \"0.0.0.0:80\"");
        let behind_a_proxy = parse("url = \"https://cloud.example.com\"\naddress = \"0.0.0.0:80\"");

        assert!(own.is_ok());
        assert!(matches!(others, Err(ConfigError::Unencrypted(_))));
        assert!(behind_a_proxy.is_ok());
    }

    #[test]
    fn a_cloud_that_others_may_reach_is_not_for_its_own_machine_alone() {
        for (server, is_own) in [
            ("url = \"http://127.0.0.1:8012\"", true),
            (
                "url = \"http://[::1]:8012\"\naddress = \"[::1]:8012\"",
                true,
            ),
            ("url = \"http://localhost:8012\"", true),
            ("url = \"https://cloud.example.com\"", false),
            ("url = \"http://localhost.example.com\"", false),
            (
                "url = \"https://localhost\"\naddress = \"0.0.0.0:443\"",
                false,
            ),
            (
                "url = \"http://127.0.0.1\"\ntrusted_proxies = [\"127.0.0.1\"]",
                false,
            ),
        ] {
            let config = parse(server).unwrap();
            assert_eq!(config.server.is_for_own_machine(), is_own, "{server}");
        }
    }

    #[test]
    fn a_misspelt_setting_is_an_error() {
        let error = parse("url = \"http://127.0.0.1\"\ntrusted_proxy = []").unwrap_err();

        assert!(error.to_string().contains("trusted_proxy"), "{error}");
    }

    #[test]
    fn nobody_is_forgotten_without_being_told() {
        let with = |retention: &str| {
            parse(&format!(
                "url = \"http://127.0.0.1\"\n[retention]\n{retention}"
            ))
        };
        let mail =
            "\n[mail]\nserver = \"mail.example.com\"\nport = 587\nfrom = \"cloud@example.com\"";

        assert!(with(&format!("unused_account_days = 365{mail}")).is_ok());
        let untold = with("unused_account_days = 365").unwrap_err();
        assert!(matches!(untold, ConfigError::Untold), "{untold}");
        for retention in [
            "unused_account_days = 30",
            "unused_account_days = 365\nnotice_days = 10",
        ] {
            let error = with(retention).unwrap_err();
            assert!(matches!(error, ConfigError::TooShort(30)), "{error}");
        }
    }

    #[test]
    fn the_example_has_the_defaults() {
        let example = include_str!("../../../examples/cloud.toml");
        let config = Config::parse(example).unwrap();

        assert_eq!((config.logins.len(), config.devices.len()), (0, 0));
        assert!(config.mail.is_none());
        assert_eq!(
            format!("{:?}", config.limits),
            format!("{:?}", Limits::default())
        );
        assert_eq!(
            format!("{:?}", config.retention),
            format!("{:?}", Retention::default())
        );
        let accounts = Accounts {
            admins: Vec::new(),
            ..config.accounts
        };
        assert_eq!(
            format!("{accounts:?}"),
            format!("{:?}", Accounts::default())
        );
        assert_eq!(config.server.address, get_default_address());
    }

    #[test]
    fn what_is_off_in_the_example_can_be_turned_on() {
        let example = include_str!("../../../examples/cloud.toml");
        let lines = example.lines().map(|line| match line.strip_prefix('#') {
            Some(setting) if !setting.is_empty() && !setting.starts_with(' ') => setting,
            _ => line,
        });
        let mut config = Config::parse(&lines.collect::<Vec<_>>().join("\n")).unwrap();

        assert_eq!((config.logins.len(), config.devices.len()), (2, 1));
        assert!(config.mail.is_some());
        assert_eq!(config.retention.unused_account_days, Some(730));
        assert_eq!(config.retention.job_days, Some(365));
        assert!(config.privacy.policy_url.take().is_some());
        assert_eq!(config.privacy.list_missing(), Vec::<&str>::new());
    }

    #[test]
    fn the_policy_of_an_operator_needs_no_other_setting() {
        let mut privacy = Privacy::default();
        assert_eq!(privacy.list_missing().len(), 9);

        privacy.policy_url = Some("https://example.com/privacy".parse().unwrap());
        assert_eq!(privacy.list_missing(), Vec::<&str>::new());
    }

    #[test]
    fn a_misspelt_setting_of_a_login_is_an_error() {
        let login = "name = \"a\"\ntitle = \"A\"\nclient_id = \"b\"\nclient_secret = \"c\"\n";
        let read = |settings: &str| {
            Config::parse(&format!(
                "server.url = \"http://127.0.0.1\"\ndatabase.url = \"sqlite://a\"\n[[logins]]\n{login}{settings}"
            ))
        };

        assert!(read("kind = \"github\"").is_ok());
        for (settings, word) in [
            (
                "kind = \"github\"\nemail_domain = [\"example.com\"]",
                "email_domain",
            ),
            (
                "kind = \"github\"\nissuer = \"https://example.com\"",
                "issuer",
            ),
            ("kind = \"openid\"", "issuer"),
        ] {
            let error = read(settings).unwrap_err();
            assert!(error.to_string().contains(word), "{settings}: {error}");
        }
    }
}
