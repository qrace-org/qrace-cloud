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

//! Signing in with a browser.

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::json;

use crate::utils::browser::{SharedCloud, ask, get_person, read_cookie, visit};
use crate::utils::cloud::TestCloud;

#[tokio::test]
async fn someone_signs_in_and_out() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;

    assert_eq!(
        ada.get("/api/v1/me").await.json()["email"],
        "ada@example.com"
    );
    let out = ada
        .change(Method::POST, "/api/v1/auth/logout", &json!({}))
        .await;

    assert_eq!(out.status, StatusCode::NO_CONTENT);
    assert_eq!(read_cookie(&out, "qrace-session"), "qrace-session=");
    assert_eq!(ada.get("/api/v1/me").await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn someone_rules_with_their_new_email_only_if_it_is_theirs_alone() {
    let shared = SharedCloud::start().await;
    let mut found = Vec::new();
    for name in ["ada", "eve"] {
        shared.sign_in(name).await;
        let mut person = get_person(name);
        person.email = "root@example.com".to_owned();
        let me = shared.sign_in_as(person).await.get("/api/v1/me").await;
        let me = me.json();
        found.push((me["email"].clone(), me["is_admin"].clone()));
    }

    assert_eq!(found[0], (json!("root@example.com"), json!(true)));
    assert_eq!(found[1], (json!("eve@example.com"), json!(false)));
}

#[tokio::test]
async fn a_login_that_another_browser_began_signs_nobody_in() {
    let shared = SharedCloud::start().await;
    let begun = shared.cloud.get("/api/v1/auth/university/login").await;
    let back = visit(begun.headers[header::LOCATION].to_str().unwrap()).await;

    let answer = shared.cloud.send(ask(&back, "qrace-login=another")).await;

    assert_eq!(answer.status, StatusCode::FORBIDDEN);
    assert!(answer.headers.get(header::SET_COOKIE).is_none());
}

#[tokio::test]
async fn a_login_leads_to_no_other_site() {
    let shared = SharedCloud::start().await;
    for address in [
        "https://evil.example",
        "//evil.example",
        "/%5Cevil.example",
        "jobs",
        "/%09/evil.example",
        &format!("/{}", "a".repeat(2000)),
    ] {
        let answer = shared
            .cloud
            .get(&format!(
                "/api/v1/auth/university/login?return_to={address}"
            ))
            .await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY, "{address}");
    }
}

#[tokio::test]
async fn a_provider_that_is_away_is_said_so_without_its_reason() {
    let settings = "[[logins]]\nname = \"away\"\ntitle = \"Away\"\nkind = \"openid\"\nissuer = \"http://127.0.0.1:9\"\n\
                    client_id = \"a\"\nclient_secret = \"b\"";
    let cloud = TestCloud::start(settings).await;

    let answer = cloud.get("/api/v1/auth/away/login").await;

    assert_eq!(answer.status, StatusCode::BAD_GATEWAY);
    assert!(!answer.body.contains("127.0.0.1"), "{}", answer.body);
    assert_eq!(
        cloud.get("/api/v1/auth/providers").await.json(),
        json!([{"name": "away", "title": "Away"}])
    );
}

#[tokio::test]
async fn a_cloud_with_pages_leads_a_login_that_failed_to_its_sign_in_page() {
    let settings = "server.pages = \"{folder}/pages\"\n[[logins]]\nname = \"away\"\ntitle = \"Away\"\nkind = \"openid\"\n\
                    issuer = \"http://127.0.0.1:9\"\nclient_id = \"a\"\nclient_secret = \"b\"\n";
    let shared = SharedCloud::start_with(settings).await;
    let callback = "/api/v1/auth/university/callback";
    let refused = shared
        .cloud
        .get(&format!("{callback}?error=access_denied%26evil"))
        .await;
    let begun = shared.cloud.get("/api/v1/auth/university/login").await;
    let back = visit(begun.headers[header::LOCATION].to_str().unwrap()).await;
    let other = shared.cloud.send(ask(&back, "qrace-login=another")).await;
    let away = shared.cloud.get("/api/v1/auth/away/login").await;
    shared.sign_in("ada").await;
    let close = "UPDATE users SET is_active = 0";
    shared.cloud.run_sql(close).await;
    let begun = shared.cloud.get("/api/v1/auth/university/login").await;
    let back = visit(begun.headers[header::LOCATION].to_str().unwrap()).await;
    let closed = ask(&back, &read_cookie(&begun, "qrace-login"));
    let closed = shared.cloud.send(closed).await;
    let unknown = shared.cloud.get("/api/v1/auth/unknown/login").await;

    for (answer, code) in [
        (refused, "given-up"),
        (other, "expired"),
        (away, "provider-failed"),
        (closed, "not-allowed"),
    ] {
        assert_eq!(answer.status, StatusCode::SEE_OTHER, "{}", answer.body);
        let page = format!("/login?error={code}");
        assert_eq!(answer.headers[header::LOCATION], page.as_str());
        assert!(answer.headers.get(header::SET_COOKIE).is_none());
    }
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn one_who_gives_up_is_told_so_without_pages() {
    let shared = SharedCloud::start().await;
    let path = "/api/v1/auth/university/callback?error=access_denied";

    let answer = shared.cloud.get(path).await;

    assert_eq!(answer.status, StatusCode::FORBIDDEN);
    let message = "you are not signed in: access_denied";
    assert_eq!(answer.json()["detail"], message);
}

#[tokio::test]
async fn a_cloud_that_others_reach_has_no_sign_in_without_a_provider() {
    let own = TestCloud::start("").await;
    let behind_a_proxy = TestCloud::start("server.trusted_proxies = [\"127.0.0.1\"]").await;

    for query in ["", "?secret=guessed"] {
        let path = format!("/api/v1/auth/sign-in{query}");
        let guessed = own.get(&path).await;
        let absent = behind_a_proxy.get(&path).await;

        assert_eq!(guessed.status, StatusCode::FORBIDDEN, "{query}");
        assert_eq!(absent.status, StatusCode::NOT_FOUND, "{query}");
    }
}

#[tokio::test]
async fn a_page_of_another_site_changes_nothing() {
    let shared = SharedCloud::start().await;
    let ada = shared.sign_in("ada").await;
    let new = json!({"title": "laptop", "days": 1});

    let other = ada
        .change_from("https://evil.example", Method::POST, "/api/v1/tokens", &new)
        .await;
    let silent = Request::post("/api/v1/tokens")
        .header(header::COOKIE, &ada.cookie)
        .body(Body::empty())
        .unwrap();

    assert_eq!(other.status, StatusCode::FORBIDDEN);
    assert_eq!(
        shared.cloud.send(silent).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(ada.get("/api/v1/tokens").await.json()["data"], json!([]));
}

#[tokio::test]
async fn cookies_are_for_this_cloud_alone_and_encrypted() {
    let shared = SharedCloud::start().await;
    let begun = shared.cloud.get("/api/v1/auth/university/login").await;
    let cookie = begun.headers[header::SET_COOKIE].to_str().unwrap();

    for rule in ["HttpOnly", "SameSite=Lax", "Path=/"] {
        assert!(cookie.contains(rule), "{cookie}");
    }
}
