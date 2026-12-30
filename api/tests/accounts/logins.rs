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

use qrace_cloud::services::accounts::AccountError;
use qrace_cloud::services::accounts::login::{
    Beginning, Logins, ProviderConfig, ProviderKind, Return, Secret,
};
use url::Url;

use crate::utils::accounts::Accounts;
use crate::utils::login::{CLIENT_ID, CLIENT_SECRET, Fault, Person, TestProvider};

const PROVIDER: &str = "university";

/// A login with one provider, of which a test changes what it needs.
fn configure(kind: ProviderKind) -> ProviderConfig {
    ProviderConfig {
        name: PROVIDER.to_owned(),
        title: "The University".to_owned(),
        kind,
        client_id: CLIENT_ID.to_owned(),
        client_secret: Secret::new(CLIENT_SECRET),
        email_domains: vec!["example.com".to_owned()],
        is_linked_by_email: false,
    }
}

fn speak_openid(provider: &TestProvider) -> ProviderKind {
    ProviderKind::OpenId {
        issuer: provider.url.clone(),
        is_email_trusted: false,
    }
}

fn speak_github(provider: &TestProvider) -> ProviderKind {
    let url = provider.url.join("github").unwrap();
    ProviderKind::GitHub {
        url: url.clone(),
        api_url: url,
    }
}

fn get_ada(is_email_checked: Option<bool>) -> Person {
    Person {
        subject: 1,
        email: "Ada@Example.com".to_owned(),
        is_email_checked,
    }
}

fn start(accounts: &Accounts, config: ProviderConfig) -> Logins {
    let get_callback = |name: &str| {
        format!("http://localhost/auth/{name}/callback")
            .parse()
            .unwrap()
    };
    Logins::new(accounts.db.clone(), vec![config], get_callback).unwrap()
}

/// Goes to the provider as a browser does, and brings back the code.
async fn visit(beginning: &Beginning) -> String {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let answer = client.get(beginning.url.clone()).send().await.unwrap();
    let back: Url = answer.headers()["location"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(
        back.query_pairs()
            .any(|(name, value)| name == "state" && value == beginning.state)
    );
    back.query_pairs()
        .find(|(name, _)| name == "code")
        .unwrap()
        .1
        .into_owned()
}

/// Signs in whoever is at the provider, and gives their email.
async fn sign_in(logins: &Logins) -> Result<String, AccountError> {
    let beginning = logins.begin(PROVIDER, "/jobs").await?;
    let code = visit(&beginning).await;
    let back = Return {
        code: &code,
        state: &beginning.state,
        kept_state: &beginning.state,
    };
    let (user, return_to) = logins.finish(PROVIDER, &back).await?;
    assert_eq!(return_to, "/jobs");
    Ok(user.email)
}

#[tokio::test]
async fn someone_signs_in_with_either_kind_of_provider() {
    let provider = TestProvider::start(get_ada(Some(true))).await;
    for kind in [speak_openid(&provider), speak_github(&provider)] {
        let accounts = Accounts::create().await;
        let logins = start(&accounts, configure(kind.clone()));

        let email = sign_in(&logins).await.unwrap();

        assert_eq!(email, "ada@example.com", "{kind:?}");
    }
}

#[tokio::test]
async fn an_email_that_the_provider_did_not_check_opens_nothing() {
    let provider = TestProvider::start(get_ada(Some(false))).await;
    for kind in [speak_openid(&provider), speak_github(&provider)] {
        let accounts = Accounts::create().await;

        let refused = sign_in(&start(&accounts, configure(kind.clone()))).await;

        assert!(
            matches!(refused, Err(AccountError::Refused(_))),
            "{kind:?}: {refused:?}"
        );
    }
}

#[tokio::test]
async fn a_provider_that_says_nothing_of_the_email_is_believed_if_it_is_trusted() {
    let provider = TestProvider::start(get_ada(None)).await;
    let accounts = Accounts::create().await;
    let trusted = ProviderKind::OpenId {
        issuer: provider.url.clone(),
        is_email_trusted: true,
    };

    let doubted = sign_in(&start(&accounts, configure(speak_openid(&provider)))).await;
    let believed = sign_in(&start(&accounts, configure(trusted.clone()))).await;
    provider.set(get_ada(Some(false)), Fault::None);
    let denied = sign_in(&start(&accounts, configure(trusted))).await;

    assert!(matches!(doubted, Err(AccountError::Refused(_))));
    assert_eq!(believed.unwrap(), "ada@example.com");
    assert!(matches!(denied, Err(AccountError::Refused(_))));
}

#[tokio::test]
async fn an_email_of_another_domain_is_not_let_in() {
    let provider = TestProvider::start(get_ada(Some(true))).await;
    let accounts = Accounts::create().await;
    let logins = start(&accounts, configure(speak_openid(&provider)));

    for email in [
        "ada@example.com.evil.org",
        "ada@evil-example.com",
        "ada@example.com@evil.org",
    ] {
        provider.set(
            Person {
                email: email.to_owned(),
                ..get_ada(Some(true))
            },
            Fault::None,
        );
        let refused = sign_in(&logins).await;
        assert!(
            matches!(refused, Err(AccountError::Refused(_))),
            "{email}: {refused:?}"
        );
    }
}

#[tokio::test]
async fn an_answer_that_is_not_the_providers_for_this_login_is_refused() {
    let provider = TestProvider::start(get_ada(Some(true))).await;
    let accounts = Accounts::create().await;
    let logins = start(&accounts, configure(speak_openid(&provider)));

    for fault in [Fault::WrongKey, Fault::WrongAudience, Fault::WrongNonce] {
        provider.set(get_ada(Some(true)), fault);
        let refused = sign_in(&logins).await;
        assert!(
            matches!(refused, Err(AccountError::Provider { .. })),
            "{fault:?}: {refused:?}"
        );
    }
}

#[tokio::test]
async fn a_login_is_finished_once_and_by_the_browser_that_began_it() {
    let provider = TestProvider::start(get_ada(Some(true))).await;
    let accounts = Accounts::create().await;
    let logins = start(&accounts, configure(speak_openid(&provider)));
    let beginning = logins.begin(PROVIDER, "/").await.unwrap();
    let code = visit(&beginning).await;
    let own = Return {
        code: &code,
        state: &beginning.state,
        kept_state: &beginning.state,
    };
    let anothers = Return {
        kept_state: "another",
        ..own.clone()
    };
    let invented = Return {
        state: "invented",
        kept_state: "invented",
        ..own.clone()
    };

    for back in [anothers, invented] {
        assert!(
            matches!(
                logins.finish(PROVIDER, &back).await,
                Err(AccountError::OldLogin)
            ),
            "{back:?}"
        );
    }
    assert!(logins.finish(PROVIDER, &own).await.is_ok());
    assert!(matches!(
        logins.finish(PROVIDER, &own).await,
        Err(AccountError::OldLogin)
    ));
}

#[tokio::test]
async fn a_provider_that_would_be_asked_without_encryption_is_refused() {
    let accounts = Accounts::create().await;
    let issuer: Url = "http://login.example.com".parse().unwrap();
    let config = configure(ProviderKind::OpenId {
        issuer,
        is_email_trusted: false,
    });

    let refused = Logins::new(accounts.db.clone(), vec![config.clone()], |_| {
        "http://localhost".parse().unwrap()
    });

    assert!(refused.unwrap_err().contains("https"));
    assert!(!format!("{config:?}").contains(CLIENT_SECRET));
}
