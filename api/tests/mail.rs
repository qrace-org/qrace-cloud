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

//! The mail of the notices, sent to a server that listens in the test.

use std::sync::{Arc, Mutex};

use qrace_cloud::libs::db::Db;
use qrace_cloud::services::accounts::Users;
use qrace_cloud::services::notices::{
    Encryption, MailConfig, Mailer, NewNotice, NoticeKind, Notices, Severity,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

use crate::utils::database::TestDatabase;

/// A mail server that keeps what it gets, and answers each recipient with `verdict`.
struct MailServer {
    port: u16,
    mails: Arc<Mutex<Vec<String>>>,
}

impl MailServer {
    async fn start(verdict: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let mails = Arc::default();
        let kept = Arc::clone(&mails);
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(take_mail(stream, verdict, Arc::clone(&kept)));
            }
        });
        Self { port, mails }
    }

    fn get_mails(&self) -> Vec<String> {
        self.mails.lock().unwrap().clone()
    }
}

/// Speaks as much SMTP as a mail needs.
async fn take_mail(stream: TcpStream, verdict: &str, mails: Arc<Mutex<Vec<String>>>) {
    let mut stream = BufReader::new(stream);
    stream.write_all(b"220 ready\r\n").await.unwrap();
    let mut line = String::new();
    while stream.read_line(&mut line).await.unwrap() > 0 {
        let answer = match line.split([' ', '\r']).next().unwrap() {
            "RCPT" => verdict,
            "DATA" => {
                stream.write_all(b"354 go on\r\n").await.unwrap();
                let mut mail = String::new();
                while !mail.ends_with("\r\n.\r\n") {
                    stream.read_line(&mut mail).await.unwrap();
                }
                mails.lock().unwrap().push(mail);
                "250 kept"
            }
            _ => "250 fine",
        };
        let answer = format!("{answer}\r\n");
        stream.write_all(answer.as_bytes()).await.unwrap();
        line.clear();
    }
}

fn get_config(port: u16) -> MailConfig {
    MailConfig {
        server: "127.0.0.1".to_owned(),
        port,
        encryption: Encryption::None,
        username: None,
        password: String::new(),
        from: "The Lab <cloud@example.com>".to_owned(),
    }
}

async fn run_sql(db: &Db, statement: &'static str) {
    sqlx::query(statement).execute(db.pool()).await.unwrap();
}

async fn count(db: &Db, mail: &str) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM notices WHERE mail = $1")
        .bind(mail)
        .fetch_one(db.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn a_notice_is_mailed_once_unless_its_user_wants_none() {
    let database = TestDatabase::create().await;
    let db = Db::connect(&database.url).await.unwrap();
    let ada = Users::new(db.clone())
        .ensure("ada@example.com")
        .await
        .unwrap();
    let notices = Notices::new(db.clone());
    let server = MailServer::start("250 fine").await;
    let mailer = Mailer::new(&get_config(server.port), "https://cloud.example.com/").unwrap();
    notices
        .set_mail_refusals(&ada.id, &[NoticeKind::Time])
        .await
        .unwrap();

    let title = "Notes\r\nBcc: eve@example.com";
    let wanted = NewNotice::new(
        NoticeKind::Decision,
        Severity::Info,
        title,
        "It is granted.",
    );
    let refused = NewNotice::new(NoticeKind::Time, Severity::Info, "Little time", "Hurry.");
    notices.tell(&ada.id, &wanted).await.unwrap();
    notices.tell(&ada.id, &refused).await.unwrap();
    notices.announce(&wanted).await.unwrap();
    mailer.send_due(&notices).await.unwrap();
    mailer.send_due(&notices).await.unwrap();

    let mails = server.get_mails();
    assert_eq!(mails.len(), 1, "{mails:?}");
    let mail = &mails[0];
    assert!(mail.contains("To: ada@example.com"), "{mail}");
    assert!(mail.contains("It is granted."), "{mail}");
    assert!(mail.contains("https://cloud.example.com/"), "{mail}");
    assert!(!mail.contains("\nBcc:"), "{mail}");
}

#[tokio::test]
async fn a_mail_that_is_not_taken_is_tried_again_and_then_given_up() {
    let database = TestDatabase::create().await;
    let db = Db::connect(&database.url).await.unwrap();
    let ada = Users::new(db.clone())
        .ensure("ada@example.com")
        .await
        .unwrap();
    let notices = Notices::new(db.clone());
    let server = MailServer::start("451 come again").await;
    let mailer = Mailer::new(&get_config(server.port), "https://cloud.example.com/").unwrap();
    let notice = NewNotice::new(NoticeKind::Decision, Severity::Info, "Notes", "Granted.");
    notices.tell(&ada.id, &notice).await.unwrap();

    for _ in 0..4 {
        mailer.send_due(&notices).await.unwrap();
        run_sql(&db, "UPDATE notices SET mail_due_at = 0").await;
    }
    assert_eq!(count(&db, "waiting").await, 1);
    mailer.send_due(&notices).await.unwrap();

    assert_eq!(count(&db, "failed").await, 1);
}

#[tokio::test]
async fn an_address_that_does_not_exist_is_not_tried_again() {
    let database = TestDatabase::create().await;
    let db = Db::connect(&database.url).await.unwrap();
    let ada = Users::new(db.clone())
        .ensure("ada@example.com")
        .await
        .unwrap();
    let notices = Notices::new(db.clone());
    let server = MailServer::start("550 nobody").await;
    let mailer = Mailer::new(&get_config(server.port), "https://cloud.example.com/").unwrap();
    let notice = NewNotice::new(NoticeKind::Decision, Severity::Info, "Notes", "Granted.");
    notices.tell(&ada.id, &notice).await.unwrap();

    mailer.send_due(&notices).await.unwrap();

    assert_eq!(count(&db, "failed").await, 1);
}

#[test]
fn mail_goes_unencrypted_to_this_machine_only() {
    let config = MailConfig {
        server: "smtp.example.com".to_owned(),
        ..get_config(25)
    };

    assert!(Mailer::new(&config, "https://cloud.example.com/").is_err());
}
