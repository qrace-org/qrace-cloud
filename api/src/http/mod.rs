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

//! The API, and the server that serves it.

mod auth;
mod body;
mod bookings;
mod bundles;
mod calibrators;
mod caller;
mod cookies;
mod devices;
mod encryption;
mod events;
mod files;
mod forgetting;
mod health;
mod jobs;
mod measurements;
mod notices;
mod page;
mod passphrases;
mod privacy;
mod projects;
mod registrations;
mod requests;
mod runners;
mod statistics;
mod switching;
mod telling;
mod tokens;
mod upkeep;
mod uploads;
mod users;
mod versions;

use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::panic::resume_unwind;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, DefaultBodyLimit, Request, State};
use axum::http::{HeaderName, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{TimeDelta, Utc};
use cookies::Cookies;
use events::Watchers;
use tokio::net::TcpListener;
use tokio::sync::{Mutex, watch};
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::normalize_path::NormalizePath;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use crate::addresses::{find_client, get_network};
use crate::config::Config;
use crate::error::ApiError;
use crate::libs::db::time::to_millis;
use crate::libs::db::{Db, DbError};
use crate::limiter::{Limiter, Turns};
use crate::services::accounts::login::Logins;
use crate::services::accounts::{
    AccountError, Calibrators, ClearCopies, Erasures, Keys, ProjectKeys, Projects, Requests,
    Sessions, Tokens, User, Users,
};
use crate::services::devices::{CloudKey, Devices, Handshakes, KeyError, Links};
use crate::services::files::Files;
use crate::services::jobs::{Courier, JobError, JobFiles, Jobs};
use crate::services::notices::{MailConfigError, Mailer, Notices};

/// Where the API is, below the address of a cloud. What changes in a way that breaks a program gets another number.
pub const API_PATH: &str = "/api/v1";

/// The private key of a cloud, in its folder.
pub const KEY_FILE: &str = "private-key.pem";
/// The largest body with circuits to check, in bytes. It is less than a job may have, as a check costs nobody any time.
const MAX_CHECK_BYTES: usize = 1 << 20;
const CLEANING_INTERVAL: Duration = Duration::from_secs(3600);
/// How often to look for projects with little time left.
const TIME_INTERVAL: Duration = Duration::from_secs(60);
/// How often to look for changes that nobody tells of.
const LOOK_INTERVAL: Duration = Duration::from_secs(5);
/// How long a job waits for the circuits that its program is to send.
const MAX_AWAITED: TimeDelta = TimeDelta::days(1);
/// How long a job goes on that was sent to its device, if nobody knows whether it got there.
const MAX_SENT: TimeDelta = TimeDelta::days(7);

/// What a browser is told of every answer: to guess no type, show it in no frame, and tell no other site where it was.
const SAFE_HEADERS: [(HeaderName, &str); 4] = [
    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    (header::X_FRAME_OPTIONS, "DENY"),
    (header::REFERRER_POLICY, "same-origin"),
    (
        header::CONTENT_SECURITY_POLICY,
        // The editor's language server is WebAssembly, which a policy has to allow by name.
        "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; frame-ancestors 'none'",
    ),
];

/// A cloud that is ready to serve.
#[derive(Debug)]
pub struct Cloud {
    shared: Arc<Shared>,
}

/// What every request may use.
#[derive(Debug)]
struct Shared {
    config: Config,
    db: Db,
    limiter: Limiter<IpAddr>,
    /// Of the users who have circuits checked.
    checks: Turns,
    /// Of the users whose passphrase is looked at.
    passphrases: Turns,
    cookies: Cookies,
    logins: Logins,
    sessions: Sessions,
    users: Users,
    keys: Keys,
    project_keys: ProjectKeys,
    erasures: Erasures,
    calibrators: Calibrators,
    /// Held while the devices are asked to forget, so that none is asked for the same twice at once.
    forgetting: Mutex<()>,
    clear_copies: ClearCopies,
    projects: Projects,
    files: Files,
    tokens: Tokens,
    devices: Devices,
    handshakes: Handshakes,
    links: Arc<Links>,
    jobs: Jobs,
    job_files: JobFiles,
    courier: Arc<Courier>,
    requests: Requests,
    notices: Notices,
    mailer: Option<Mailer>,
    watchers: Watchers,
    /// Whether the server stops, so that what would go on for long ends.
    is_stopping: watch::Sender<bool>,
}

/// Why a cloud does not start, or stopped.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error(transparent)]
    Database(#[from] DbError),
    /// Its users cannot be prepared.
    #[error(transparent)]
    Accounts(#[from] AccountError),
    /// A login cannot be used as it is configured.
    #[error("the logins: {0}")]
    Logins(String),
    #[error(transparent)]
    Mail(#[from] MailConfigError),
    #[error("the key of the cloud: {0}")]
    Key(#[from] KeyError),
    /// The folder of its files cannot be used.
    #[error("server.folder: {0}")]
    Files(JobError),
    #[error("the threads of the cloud: {0}")]
    Threads(std::io::Error),
    #[error("cannot serve on {0}: {1}")]
    Listen(SocketAddr, std::io::Error),
}

/// The description of the API, but for its paths.
#[derive(OpenApi)]
#[openapi(
    info(title = "qrace-cloud", description = "Shares quantum devices over the internet"),
    servers((url = "/api/v1"))
)]
struct Description;

impl Shared {
    /// Writes down who did what.
    async fn note(&self, user: &User, action: &str, subject: &str) -> Result<(), DbError> {
        self.note_of(&user.id, action, subject).await
    }

    /// Deletes the jobs whose circuits never came. What broke off while they came may have left a file.
    async fn forget_awaited(&self) -> Result<(), JobError> {
        for job_id in self.jobs.delete_awaited(MAX_AWAITED).await? {
            self.job_files.remove(&job_id).await?;
        }
        Ok(())
    }

    /// Writes down who did what, by the id of a user or as the cloud itself.
    async fn note_of(&self, actor: &str, action: &str, subject: &str) -> Result<(), DbError> {
        write_note(self.db.pool(), actor, action, subject).await
    }
}

impl Cloud {
    /// Connects to the database of a cloud, and makes ready to serve.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be used.
    pub async fn start(config: Config) -> Result<Self, StartError> {
        let db = Db::connect(&config.database.url).await?;
        let users = Users::new(db.clone());
        users.make_admins(&config.accounts.admins).await?;
        let get_callback = |provider: &str| {
            let mut url = config.server.url.clone();
            url.set_path(&format!("{API_PATH}/auth/{provider}/callback"));
            url
        };
        let logins = Logins::new(db.clone(), config.logins.clone(), get_callback)
            .map_err(StartError::Logins)?;
        let folder = &config.server.folder;
        let job_files = JobFiles::open(&folder.join("jobs"), config.limits.max_data_bytes)
            .await
            .map_err(StartError::Files)?;
        let links = Arc::new(Links::new(CloudKey::read_or_make(&folder.join(KEY_FILE))?));
        let jobs = Jobs::new(db.clone());
        let mailer = match &config.mail {
            Some(mail) => Some(Mailer::new(mail, config.server.url.as_str())?),
            None => None,
        };
        let shared = Shared {
            limiter: Limiter::new(config.limits.requests_per_minute),
            checks: Turns::default(),
            passphrases: Turns::default(),
            cookies: Cookies::new(&config.server.url),
            logins,
            sessions: Sessions::new(
                db.clone(),
                TimeDelta::hours(config.accounts.session_hours.into()),
            ),
            users,
            keys: Keys::new(db.clone()),
            project_keys: ProjectKeys::new(db.clone()),
            erasures: Erasures::new(db.clone()),
            calibrators: Calibrators::new(db.clone()),
            forgetting: Mutex::default(),
            clear_copies: ClearCopies::new(db.clone()),
            projects: Projects::new(db.clone()),
            files: Files::new(db.clone()),
            tokens: Tokens::new(db.clone()),
            devices: Devices::new(db.clone()),
            handshakes: Handshakes::default(),
            courier: Arc::new(Courier::new(jobs.clone(), job_files.clone(), links.clone())),
            links,
            jobs,
            job_files,
            requests: Requests::new(db.clone()),
            notices: Notices::new(db.clone()),
            mailer,
            watchers: Watchers::default(),
            is_stopping: watch::Sender::new(false),
            config,
            db,
        };
        Ok(Self {
            shared: Arc::new(shared),
        })
    }

    /// Does once what a cloud that is served does every hour: it forgets what has ended, or is too old to be kept.
    ///
    /// What fails is logged, and is done the next time.
    pub async fn clean_up(&self) {
        clean_up(&self.shared).await;
    }

    /// Does once what a cloud that is served does every few seconds: it tells those who look of the announcements that have
    /// started or ended, and of the devices for which another number of jobs waits, and declines what nobody has decided on in time.
    pub async fn tell_what_changed(&self) {
        self.shared.tell_what_changed().await;
    }

    /// All that a cloud answers, for a server of one's own. The server has to say where each request is from, as
    /// [`Router::into_make_service_with_connect_info`] does.
    pub fn router(&self) -> Router {
        let limits = &self.shared.config.limits;
        let quick = list_routes()
            .layer(RequestBodyLimitLayer::new(limits.max_body_bytes))
            .layer(limit_time(limits.request_seconds));
        let files = list_file_routes()
            // Axum has a limit of its own, which is lower.
            .layer(DefaultBodyLimit::disable())
            .layer(RequestBodyLimitLayer::new(limits.max_job_bytes))
            .layer(limit_time(limits.file_seconds));
        let (api, description) = quick.merge(files).split_for_parts();
        let api = api
            .route("/openapi.json", get(async move || Json(description)))
            .route("/devices/ws/{device}", get(runners::take_events))
            .route("/devices/links/{device}", get(runners::keep_link))
            .fallback(async || ApiError::NotFound("such path"));
        let mut router = Router::new().nest(API_PATH, api);
        router = match &self.shared.config.server.pages {
            // The pages find their own way below an address that is no file.
            Some(folder) => router.fallback_service(
                ServeDir::new(folder).fallback(ServeFile::new(folder.join("index.html"))),
            ),
            None => router.fallback(async || ApiError::NotFound("such path")),
        };
        for (name, value) in SAFE_HEADERS {
            let value = HeaderValue::from_static(value);
            router = router.layer(SetResponseHeaderLayer::if_not_present(name, value));
        }
        let router = router
            .layer(CatchPanicLayer::new())
            .layer(middleware::from_fn_with_state(self.shared.clone(), let_in))
            .with_state(self.shared.clone());
        // Around the routes and not on them, as it has to be done before a route is chosen: programs ask for `/devices/`.
        Router::new().fallback_service(NormalizePath::trim_trailing_slash(router))
    }

    /// Serves until `stop` ends, and then answers what it has begun.
    ///
    /// # Errors
    ///
    /// Fails if it cannot listen on its address.
    pub async fn serve(
        self,
        stop: impl Future<Output = ()> + Send + 'static,
    ) -> Result<(), StartError> {
        let listener = self.listen().await?;
        self.serve_on(listener, stop).await
    }

    /// Listens on the address that is configured. Whoever connects waits until the cloud is served there.
    ///
    /// # Errors
    ///
    /// Fails if it cannot listen on its address.
    pub async fn listen(&self) -> Result<TcpListener, StartError> {
        let address = self.shared.config.server.address;
        TcpListener::bind(address)
            .await
            .map_err(|error| StartError::Listen(address, error))
    }

    /// Serves as [`serve`](Self::serve) does, on an address that is listened on already.
    ///
    /// # Errors
    ///
    /// Fails if it cannot serve there.
    pub async fn serve_on(
        self,
        listener: TcpListener,
        stop: impl Future<Output = ()> + Send + 'static,
    ) -> Result<(), StartError> {
        let address = self.shared.config.server.address;
        let to_error = |error| StartError::Listen(address, error);
        tracing::info!("{} is served on {address}", self.shared.config.server.url);
        let missing = self.shared.config.privacy.list_missing();
        if !missing.is_empty() {
            tracing::warn!(
                "the privacy policy lacks what these settings of [privacy] say: {}",
                missing.join(", ")
            );
        }
        let service = self
            .router()
            .into_make_service_with_connect_info::<SocketAddr>();
        let chores = [
            tokio::spawn(clean_up_hourly(self.shared.clone())),
            tokio::spawn(tell_of_time(self.shared.clone())),
            tokio::spawn(send_mail(self.shared.clone())),
            tokio::spawn(tell_what_changed(self.shared.clone())),
        ];
        let shared = self.shared.clone();
        let stop = async move {
            stop.await;
            shared.is_stopping.send_replace(true);
        };
        let served = axum::serve(listener, service)
            .with_graceful_shutdown(stop)
            .await;
        for chore in chores {
            chore.abort();
        }
        served.map_err(to_error)?;
        self.shared.db.close().await;
        Ok(())
    }
}

/// Writes the OpenAPI description of the API, as JSON.
#[must_use]
pub fn write_openapi() -> String {
    let description = list_routes().merge(list_file_routes()).into_openapi();
    description
        .to_pretty_json()
        .expect("a description is plain data")
}

/// The routes of the API, each with its description.
fn list_routes() -> OpenApiRouter<Arc<Shared>> {
    OpenApiRouter::with_openapi(Description::openapi())
        .routes(routes!(health::get_health))
        .routes(routes!(auth::list_providers))
        .routes(routes!(auth::begin_login))
        .routes(routes!(auth::finish_login))
        .routes(routes!(auth::sign_in))
        .routes(routes!(auth::log_out))
        .routes(routes!(users::get_me, privacy::delete_me))
        .routes(routes!(
            passphrases::get_passphrase,
            passphrases::set_passphrase,
            passphrases::change_passphrase,
            passphrases::delete_passphrase
        ))
        .routes(routes!(passphrases::unlock))
        .routes(routes!(passphrases::recover))
        .routes(routes!(passphrases::renew_recovery_code))
        .routes(routes!(users::list_users))
        .routes(routes!(users::change_user, privacy::delete_user))
        .routes(routes!(
            calibrators::grant_calibration,
            calibrators::take_back_calibration
        ))
        .routes(routes!(privacy::get_privacy))
        .routes(routes!(privacy::get_my_data))
        .routes(routes!(statistics::list_job_statistics))
        .routes(routes!(statistics::choose_statistics))
        .routes(routes!(projects::list_projects, projects::create_project))
        .routes(routes!(
            projects::get_project,
            projects::change_project,
            projects::delete_project
        ))
        .routes(routes!(projects::get_project_name))
        .routes(routes!(projects::list_members, projects::add_member))
        .routes(routes!(projects::remove_member))
        .routes(routes!(encryption::get_encryption))
        .routes(routes!(encryption::list_lost_projects))
        .routes(routes!(encryption::list_projects_lost_with))
        .routes(routes!(encryption::confirm_member))
        .routes(routes!(encryption::accept_key))
        .routes(routes!(encryption::accept_device))
        .routes(routes!(files::get_archive))
        .routes(routes!(
            files::get_file,
            files::rename_file,
            files::delete_file
        ))
        .routes(routes!(files::show_cursor))
        .routes(routes!(versions::list_versions, versions::create_version))
        .routes(routes!(versions::get_version, versions::delete_version))
        .routes(routes!(tokens::list_tokens, tokens::create_token))
        .routes(routes!(tokens::delete_token))
        .routes(routes!(tokens::get_token_rules))
        .routes(routes!(devices::list_devices, registrations::add_device))
        .routes(routes!(devices::get_device, registrations::delete_device))
        .routes(routes!(registrations::renew_token))
        .routes(routes!(registrations::register_runner))
        .routes(routes!(devices::get_calibration))
        .routes(routes!(devices::get_public_key))
        .routes(routes!(bookings::list_bookings, bookings::create_booking))
        .routes(routes!(bookings::change_booking, bookings::cancel_booking))
        .routes(routes!(bookings::get_booking_rules))
        .routes(routes!(upkeep::switch_device))
        .routes(routes!(upkeep::list_recalibrations))
        .routes(routes!(upkeep::list_recalibration_nodes))
        .routes(routes!(upkeep::list_recalibration_results))
        .routes(routes!(
            upkeep::schedule_recalibration,
            upkeep::stop_recalibration
        ))
        .routes(routes!(upkeep::cancel_recalibration))
        .routes(routes!(upkeep::list_recipes))
        .routes(routes!(upkeep::run_recipe))
        .routes(routes!(jobs::list_jobs, jobs::create_job))
        .routes(routes!(jobs::get_job, jobs::delete_job))
        .routes(routes!(jobs::estimate_job))
        .routes(routes!(jobs::cancel_job))
        .routes(routes!(uploads::cancel_upload))
        .routes(routes!(requests::list_requests, requests::create_request))
        .routes(routes!(requests::get_request, requests::withdraw_request))
        .routes(routes!(requests::decide_request))
        .routes(routes!(notices::list_notices, notices::announce))
        .routes(routes!(notices::delete_announcement))
        .routes(routes!(notices::note_read))
        .routes(routes!(notices::note_all_read))
        .routes(routes!(notices::get_mail, notices::choose_mail))
        .routes(routes!(events::watch_changes))
}

/// The routes of files, which may be large and take their time.
fn list_file_routes() -> OpenApiRouter<Arc<Shared>> {
    OpenApiRouter::new()
        .routes(routes!(bundles::get_bundle, bundles::add_bundle))
        .layer(DefaultBodyLimit::max(bundles::MAX_BUNDLE_BYTES))
        .routes(routes!(
            files::list_files,
            files::create_file,
            files::rename_folder,
            files::delete_folder
        ))
        .routes(routes!(files::replace_content))
        .routes(routes!(files::list_file_changes, files::change_file))
        .layer(DefaultBodyLimit::max(files::MAX_BODY_BYTES))
        .routes(routes!(jobs::check_circuits))
        // Each of these is for the routes right above it, as those before have their own.
        .layer(DefaultBodyLimit::max(MAX_CHECK_BYTES))
        .routes(routes!(uploads::upload_circuits))
        .routes(routes!(uploads::get_data))
        .routes(routes!(uploads::get_circuits))
        .routes(routes!(measurements::list))
        .routes(routes!(measurements::get))
        .routes(routes!(switching::set_encryption))
}

/// Ends a request that takes longer than this.
fn limit_time(seconds: u64) -> TimeoutLayer {
    TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, Duration::from_secs(seconds))
}

/// Forgets what has ended or is too old, from time to time.
async fn clean_up_hourly(shared: Arc<Shared>) {
    let mut times = tokio::time::interval(CLEANING_INTERVAL);
    loop {
        times.tick().await;
        clean_up(&shared).await;
    }
}

/// Forgets what has ended or is too old. A fault is logged, and holds up nothing else.
async fn clean_up(shared: &Arc<Shared>) {
    if let Err(error) = shared.sessions.forget_ended().await {
        tracing::error!("what has ended is not cleaned up: {error}");
    }
    if let Err(error) = shared.forget_awaited().await {
        tracing::error!("jobs whose circuits never came are not cleaned up: {error}");
    }
    if let Err(error) = shared.jobs.give_up_on_sent(MAX_SENT).await {
        tracing::error!("jobs that may not have reached their device are not ended: {error}");
    }
    if let Err(error) = shared.forget_old().await {
        tracing::error!("what is too old is not forgotten: {error}");
    }
}

/// Tells who has little time left, from time to time.
async fn tell_of_time(shared: Arc<Shared>) {
    let mut times = tokio::time::interval(TIME_INTERVAL);
    loop {
        times.tick().await;
        if let Err(error) = shared.tell_of_time().await {
            tracing::error!("those with little time left are not told: {error}");
        }
    }
}

/// Tells those who look of what nobody else tells, every few seconds.
async fn tell_what_changed(shared: Arc<Shared>) {
    let mut times = tokio::time::interval(LOOK_INTERVAL);
    loop {
        times.tick().await;
        shared.tell_what_changed().await;
    }
}

/// Writes into the audit who did what, by the id of a user or as the cloud itself.
async fn write_note(
    database: impl sqlx::AnyExecutor<'_>,
    actor: &str,
    action: &str,
    subject: &str,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO audit (id, happened_at, actor, action, subject) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(to_millis(Utc::now()))
    .bind(actor)
    .bind(action)
    .bind(subject)
    .execute(database)
    .await?;
    Ok(())
}

/// Sends the mail of the notices, if there is a server for it.
async fn send_mail(shared: Arc<Shared>) {
    if let Some(mailer) = &shared.mailer {
        mailer.run(&shared.notices).await;
    }
}

/// Does something to its end, also if the one who asked for it has gone meanwhile, as it changes a device and then the database.
async fn finish<T: Send + 'static>(
    work: impl Future<Output = Result<T, ApiError>> + Send + 'static,
) -> Result<T, ApiError> {
    match tokio::spawn(work).await {
        Ok(result) => result,
        Err(error) => resume_unwind(error.into_panic()),
    }
}

/// Lets a request in, unless too many came from where it is from, and logs it.
async fn let_in(
    State(shared): State<Arc<Shared>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    let began = Instant::now();
    let client = find_client(
        peer.ip(),
        request.headers(),
        &shared.config.server.trusted_proxies,
    );
    let method = request.method().clone();
    // Without what follows the `?`, which may be a secret.
    let path = request.uri().path().to_owned();
    let response = match shared.limiter.count(get_network(client), began) {
        Ok(()) => next.run(request).await,
        Err(wait) => ApiError::TooMany(wait).into_response(),
    };
    tracing::info!(
        "{client} {method} {path} {} {:?}",
        response.status().as_u16(),
        began.elapsed()
    );
    response
}
