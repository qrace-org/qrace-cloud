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

//! The mail of the notices.

use std::time::Duration;

use lettre::message::Mailbox;
use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use serde::Deserialize;

use crate::services::notices::store::{Mail, NoticeError, Notices};

/// How often the mailer looks for mail that is due.
const INTERVAL: Duration = Duration::from_secs(10);
const TIMEOUT: Duration = Duration::from_secs(30);

/// The server that sends the mail of a cloud.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailConfig {
    pub server: String,
    pub port: u16,
    #[serde(default)]
    pub encryption: Encryption,
    /// Without one, the cloud does not sign in to the server.
    pub username: Option<String>,
    #[serde(default)]
    pub password: String,
    /// Whom the mail is from, as `The Lab <cloud@example.com>`.
    pub from: String,
}

/// How the way to a mail server is kept from others.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Encryption {
    /// From the first byte, usually on port 465.
    Tls,
    /// After a greeting, usually on port 587. A server that cannot is not used.
    #[default]
    Starttls,
    /// Not at all, for a server on the same machine.
    None,
}

/// Why no mail can be sent as it is configured.
#[derive(Debug, thiserror::Error)]
pub enum MailConfigError {
    #[error("mail.from is not an address of an email")]
    From(#[from] lettre::address::AddressError),
    #[error("mail.server cannot be used: {0}")]
    Server(#[from] lettre::transport::smtp::Error),
    #[error("mail.encryption may be \"none\" only for a server on this machine, 127.0.0.1")]
    Unencrypted,
}

/// Sends the mail of the notices.
#[derive(Debug)]
pub struct Mailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
    /// What each mail ends with: where it is from.
    footer: String,
}

impl Mailer {
    /// Makes ready to send mail for the cloud with this address.
    ///
    /// # Errors
    ///
    /// Fails if the configuration cannot be used. Whether the server is there shows with the first mail.
    pub fn new(config: &MailConfig, cloud_url: &str) -> Result<Self, MailConfigError> {
        let server = config.server.as_str();
        let builder = match config.encryption {
            Encryption::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(server)?,
            Encryption::Starttls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(server)?,
            Encryption::None if server == "127.0.0.1" => {
                AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(server)
            }
            Encryption::None => return Err(MailConfigError::Unencrypted),
        };
        let mut builder = builder.port(config.port).timeout(Some(TIMEOUT));
        if let Some(username) = &config.username {
            builder =
                builder.credentials(Credentials::new(username.clone(), config.password.clone()));
        }
        Ok(Self {
            transport: builder.build(),
            from: config.from.parse()?,
            footer: format!("This is from {cloud_url}, where you can choose which mail you get."),
        })
    }

    /// Sends the mail of the notices, for as long as it is polled.
    pub async fn run(&self, notices: &Notices) {
        let mut times = tokio::time::interval(INTERVAL);
        loop {
            times.tick().await;
            if let Err(error) = self.send_due(notices).await {
                tracing::error!("the mail of the notices is not sent: {error}");
            }
        }
    }

    /// Sends all mail that is due, one at a time.
    ///
    /// # Errors
    ///
    /// Fails if the database does. A mail that the server does not take is tried again later.
    pub async fn send_due(&self, notices: &Notices) -> Result<(), NoticeError> {
        while let Some(mail) = notices.find_mail().await? {
            // Before it is sent, as a fault afterwards would send it again and again.
            notices.note_attempt(&mail.notice_id).await?;
            match self.send(&mail).await {
                Ok(()) => notices.note_sent(&mail.notice_id).await?,
                Err(failure) => {
                    tracing::warn!(
                        "the mail of notice {} is not sent: {}",
                        mail.notice_id,
                        failure.reason
                    );
                    notices
                        .note_failed(&mail.notice_id, failure.is_for_good)
                        .await?;
                }
            }
        }
        Ok(())
    }

    /// Hands one mail to the server.
    async fn send(&self, mail: &Mail) -> Result<(), Failure> {
        let to = mail.email.parse().map_err(|_| Failure {
            // Without the address, which is personal and would stay in the log.
            reason: "the address of its user is none for mail".to_owned(),
            is_for_good: true,
        })?;
        let message = Message::builder()
            .from(self.from.clone())
            .to(Mailbox::new(None, to))
            .subject(mail.title.replace(char::is_control, " "))
            .header(ContentType::TEXT_PLAIN)
            .body(format!("{}\n\n-- \n{}\n", mail.body, self.footer))
            .map_err(|error| Failure {
                reason: error.to_string(),
                is_for_good: true,
            })?;
        match self.transport.send(message).await {
            Ok(_) => Ok(()),
            Err(error) => Err(Failure {
                is_for_good: error.is_permanent(),
                // What a server says to a refusal may name the user, whose address is not for the log.
                reason: match error.status() {
                    Some(code) => format!("the server answered {code}"),
                    None => error.to_string(),
                },
            }),
        }
    }
}

/// Why a mail was not sent.
struct Failure {
    reason: String,
    /// Whether trying again is of no use.
    is_for_good: bool,
}
