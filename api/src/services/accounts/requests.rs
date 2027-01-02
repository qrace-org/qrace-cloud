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

//! What users ask for, and those who decide on it.

use chrono::{DateTime, TimeDelta, Utc};
use serde_json::Value;
use sqlx::any::AnyRow;
use sqlx::{Any, Row, Transaction};
use uuid::Uuid;

use crate::libs::db::Db;
use crate::libs::db::time::{from_millis, to_millis};
use crate::services::accounts::calibrators::{Calibrators, insert_calibrator};
use crate::services::accounts::error::AccountError;
use crate::services::accounts::projects::{
    Projects, await_encryption, insert_member, insert_project, to_microseconds, to_seconds,
};
use crate::services::accounts::users::User;

/// The most that a user asks for in a day, as each request is a mail to someone.
const MAX_A_DAY: i64 = 20;
/// How long a decision takes at most to get from a device into the database.
const DECISION_TIME: TimeDelta = TimeDelta::minutes(1);
const SELECT: &str = "SELECT requests.*, users.email, deciders.email AS decider_email, projects.name AS project_name \
     FROM requests JOIN users ON users.id = requests.user_id LEFT JOIN users AS deciders ON deciders.id = decided_by \
     LEFT JOIN projects ON projects.id = requests.project_id";
/// Whether the user `$1`, who is an administrator if `$2`, decides on a request. Who joins a project is for its owner alone.
const MAY_DECIDE: &str =
    "(CASE WHEN kind = 'membership' THEN projects.owner_id = $1 ELSE $2 = 1 END)";

/// What a user asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Wish {
    /// A project of which they are the owner.
    NewProject {
        name: String,
        description: String,
        qpu_seconds: f64,
        /// Whether it is encrypted from its start.
        is_encrypted: bool,
    },
    /// More time for a project of theirs.
    Time {
        project_id: String,
        qpu_seconds: f64,
    },
    /// More storage for the files of a project of theirs.
    Storage { project_id: String, bytes: i64 },
    /// Leave for the jobs of a project of theirs to have pulses of their own.
    Pulses { project_id: String },
    /// To be a member of a project.
    Membership { project_id: String },
    /// Leave to calibrate a device.
    Calibration { device: String },
    /// The approval of a booking for calibration. The cloud asks for it when a user makes or moves one.
    Booking(BookingWish),
}

/// A booking for calibration that is to be approved.
#[derive(Debug, Clone, PartialEq)]
pub struct BookingWish {
    pub device: String,
    /// The id that the runner of the device gave to it.
    pub booking_id: String,
    /// The project that it is for, if it is for one.
    pub project_id: Option<String>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
}

/// What has become of a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestStatus {
    Pending,
    Granted,
    Declined,
    Withdrawn,
}

/// What a user asked for, and what became of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: String,
    pub user_id: String,
    /// The email of the user.
    pub email: String,
    pub wish: Wish,
    /// The name of the real device, if it is about the digital twin of one.
    pub twin_of: Option<String>,
    /// The project it is about, or the one that was made when a new project was granted.
    pub project_id: Option<String>,
    /// The name of the project it is about. Empty if it is about none.
    pub project_name: String,
    /// Why they ask.
    pub reason: String,
    pub status: RequestStatus,
    /// What the one who decided had to say.
    pub answer: Option<String>,
    pub created_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
    /// The email of the one who decided, unless their account is deleted.
    pub decided_by: Option<String>,
    /// The time that was given, if it asked for time and was granted.
    pub granted_qpu_seconds: Option<f64>,
}

/// What is decided on a request.
#[derive(Debug, Clone, Copy, Default)]
pub struct Decision<'a> {
    pub is_granted: bool,
    /// The time to give, where it is another than was asked for.
    pub qpu_seconds: Option<f64>,
    /// What the one who decides has to say.
    pub answer: &'a str,
}

/// Which requests to list.
#[derive(Debug, Clone, Copy, Default)]
pub struct RequestFilter {
    /// Those that the user decides on, and not those they made.
    pub is_to_decide: bool,
    /// All for `None`.
    pub status: Option<RequestStatus>,
}

/// The requests that a database holds.
#[derive(Debug, Clone)]
pub struct Requests {
    db: Db,
    projects: Projects,
    calibrators: Calibrators,
}

impl RequestStatus {
    /// The word for it, in the database and in the API.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Granted => "granted",
            Self::Declined => "declined",
            Self::Withdrawn => "withdrawn",
        }
    }

    /// The status that a word is for, if there is one.
    fn from_name(name: &str) -> Option<Self> {
        [
            Self::Pending,
            Self::Granted,
            Self::Declined,
            Self::Withdrawn,
        ]
        .into_iter()
        .find(|status| status.name() == name)
    }
}

impl Wish {
    /// The word for its kind, in the database and in the API.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::NewProject { .. } => "new-project",
            Self::Time { .. } => "time",
            Self::Storage { .. } => "storage",
            Self::Pulses { .. } => "pulses",
            Self::Membership { .. } => "membership",
            Self::Calibration { .. } => "calibration",
            Self::Booking(_) => "booking",
        }
    }

    /// The project it is about, if that exists already.
    #[must_use]
    pub fn project_id(&self) -> Option<&str> {
        match self {
            Self::NewProject { .. } | Self::Calibration { .. } => None,
            Self::Booking(booking) => booking.project_id.as_deref(),
            Self::Time { project_id, .. }
            | Self::Storage { project_id, .. }
            | Self::Pulses { project_id }
            | Self::Membership { project_id } => Some(project_id),
        }
    }

    /// The device it is about, if it is about one.
    #[must_use]
    pub fn device(&self) -> Option<&str> {
        match self {
            Self::Calibration { device } => Some(device),
            Self::Booking(booking) => Some(&booking.device),
            _ => None,
        }
    }

    /// The booking that it asks to approve, if it does.
    #[must_use]
    pub fn booking(&self) -> Option<&BookingWish> {
        match self {
            Self::Booking(booking) => Some(booking),
            _ => None,
        }
    }

    /// The name of the project that it asks for, if it does.
    fn new_name(&self) -> Option<&str> {
        match self {
            Self::NewProject { name, .. } => Some(name),
            _ => None,
        }
    }

    /// The time that it asks for, if it does.
    #[must_use]
    pub fn qpu_seconds(&self) -> Option<f64> {
        match self {
            Self::NewProject { qpu_seconds, .. } | Self::Time { qpu_seconds, .. } => {
                Some(*qpu_seconds)
            }
            _ => None,
        }
    }

    /// The storage that it asks for, if it does.
    #[must_use]
    pub fn file_bytes(&self) -> Option<i64> {
        match self {
            Self::Storage { bytes, .. } => Some(*bytes),
            _ => None,
        }
    }
}

impl Decision<'_> {
    /// The time that it gives to one who has a wish, if any. Fails if it gives time to a wish that has none.
    fn find_time(&self, wish: &Wish) -> Result<Option<f64>, AccountError> {
        let reason = match (wish, self.qpu_seconds) {
            (_, None) if self.is_granted => return Ok(wish.qpu_seconds()),
            (_, None) => return Ok(None),
            (_, Some(_)) if !self.is_granted => "a request that is declined gets no time",
            (Wish::Time { .. }, Some(0.0)) => "decline the request, to give it no time",
            (Wish::NewProject { .. } | Wish::Time { .. }, Some(seconds)) => {
                return Ok(Some(seconds));
            }
            _ => "the request does not ask for time",
        };
        Err(AccountError::Invalid(reason.to_owned()))
    }
}

impl Requests {
    /// The requests in a database.
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self {
            projects: Projects::new(db.clone()),
            calibrators: Calibrators::new(db.clone()),
            db,
        }
    }

    /// Asks for something.
    ///
    /// # Errors
    ///
    /// Fails if it is about a project that is not there for them, if they have asked for the same or have it already, or
    /// if they have asked for too much today.
    pub async fn create(
        &self,
        user: &User,
        wish: &Wish,
        reason: &str,
    ) -> Result<Request, AccountError> {
        self.check_subject(user, wish).await?;
        let mut transaction = self.db.begin().await?;
        check_number(&mut transaction, user).await?;
        check_is_new(&mut transaction, user, wish).await?;
        let id = insert(&mut transaction, &user.id, wish, reason).await?;
        transaction.commit().await?;
        self.get_for(user, &id).await
    }

    /// Refuses a user who has asked for too much today to ask for anything more.
    ///
    /// # Errors
    ///
    /// Fails for such a user.
    pub async fn check_may_ask(&self, user: &User) -> Result<(), AccountError> {
        let mut transaction = self.db.begin().await?;
        check_number(&mut transaction, user).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Asks for the approval of a booking for calibration. Without a reason, it takes that of the last request for it.
    ///
    /// # Errors
    ///
    /// Fails if the one who booked is gone, or the device or the project.
    pub async fn create_for_booking(
        &self,
        user_id: &str,
        booking: &BookingWish,
        reason: Option<&str>,
    ) -> Result<Request, AccountError> {
        let mut transaction = self.db.begin().await?;
        let last: Option<String> = sqlx::query_scalar(
            "SELECT reason FROM requests WHERE device = $1 AND booking_id = $2 ORDER BY created_at DESC LIMIT 1",
        )
        .bind(&booking.device)
        .bind(&booking.booking_id)
        .fetch_optional(&mut *transaction)
        .await?;
        let reason = reason.or(last.as_deref()).unwrap_or_default();
        let wish = Wish::Booking(booking.clone());
        let id = insert(&mut transaction, user_id, &wish, reason).await?;
        transaction.commit().await?;
        self.get(&id).await
    }

    /// Ends the requests for the approval of a booking that is cancelled or moved, and returns their ids.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn end_of_booking(
        &self,
        device: &str,
        booking_id: &str,
    ) -> Result<Vec<String>, AccountError> {
        Ok(sqlx::query_scalar(
            "UPDATE requests SET status = 'withdrawn', decided_at = $1 \
             WHERE device = $2 AND booking_id = $3 AND status = 'pending' RETURNING id",
        )
        .bind(to_millis(Utc::now()))
        .bind(device)
        .bind(booking_id)
        .fetch_all(self.db.pool())
        .await?)
    }

    /// Declines the requests for the approval of bookings that have started before anybody decided, and returns them. It waits a while,
    /// for a decision that is on its way.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn decline_undecided(&self, answer: &str) -> Result<Vec<Request>, AccountError> {
        let now = Utc::now();
        let ids: Vec<String> = sqlx::query_scalar(
            "UPDATE requests SET status = 'declined', answer = $1, decided_at = $2 \
             WHERE kind = 'booking' AND status = 'pending' AND starts_at <= $3 RETURNING id",
        )
        .bind(answer)
        .bind(to_millis(now))
        .bind(to_millis(now - DECISION_TIME))
        .fetch_all(self.db.pool())
        .await?;
        let mut declined = Vec::with_capacity(ids.len());
        for id in ids {
            declined.push(self.get(&id).await?);
        }
        Ok(declined)
    }

    /// Gets a request that a user made, or decides on.
    ///
    /// # Errors
    ///
    /// Fails if there is none, and in the same way if it is no concern of theirs.
    pub async fn get_for(&self, user: &User, id: &str) -> Result<Request, AccountError> {
        let statement =
            format!("{SELECT} WHERE requests.id = $3 AND (user_id = $1 OR {MAY_DECIDE})");
        let row = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(&user.id)
            .bind(i64::from(user.is_admin))
            .bind(id)
            .fetch_optional(self.db.pool())
            .await?;
        Ok(read_request(
            &row.ok_or(AccountError::NotFound("request"))?,
        )?)
    }

    /// Gets a request, whoever asks.
    async fn get(&self, id: &str) -> Result<Request, AccountError> {
        let statement = format!("{SELECT} WHERE requests.id = $1");
        let row = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(id)
            .fetch_optional(self.db.pool())
            .await?;
        Ok(read_request(
            &row.ok_or(AccountError::NotFound("request"))?,
        )?)
    }

    /// Lists the requests that a user made, or decides on, the newest first.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list(
        &self,
        user: &User,
        filter: RequestFilter,
        skip: i64,
        limit: i64,
    ) -> Result<Vec<Request>, AccountError> {
        let statement = format!(
            "{SELECT} WHERE (($3 = 0 AND user_id = $1) OR ($3 = 1 AND {MAY_DECIDE})) AND ($4 = '' OR status = $4) \
             ORDER BY requests.created_at DESC, requests.id LIMIT $5 OFFSET $6"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(&user.id)
            .bind(i64::from(user.is_admin))
            .bind(i64::from(filter.is_to_decide))
            .bind(filter.status.map(RequestStatus::name).unwrap_or_default())
            .bind(limit)
            .bind(skip)
            .fetch_all(self.db.pool())
            .await?;
        Ok(rows.iter().map(read_request).collect::<Result<_, _>>()?)
    }

    /// Lists the requests to join a project that nobody has decided on, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn list_to_join(&self, project_id: &str) -> Result<Vec<Request>, AccountError> {
        let statement = format!(
            "{SELECT} WHERE requests.project_id = $1 AND kind = 'membership' AND status = 'pending' \
             ORDER BY requests.created_at, requests.id"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(project_id)
            .fetch_all(self.db.pool())
            .await?;
        Ok(rows.iter().map(read_request).collect::<Result<_, _>>()?)
    }

    /// Lists the users who decide on a request: the administrators, or the owner of the project that someone wants to join.
    ///
    /// # Errors
    ///
    /// Fails if the database does, or if the project is gone.
    pub async fn list_deciders(&self, request: &Request) -> Result<Vec<String>, AccountError> {
        if let Wish::Membership { project_id } = &request.wish {
            return Ok(vec![self.projects.get(project_id).await?.owner_id]);
        }
        let ids = sqlx::query_scalar("SELECT id FROM users WHERE is_admin = 1 AND is_active = 1")
            .fetch_all(self.db.pool())
            .await?;
        Ok(ids)
    }

    /// Gets a request that a user may decide so.
    ///
    /// # Errors
    ///
    /// Fails as [`decide`](Self::decide) would, unless what it asks for cannot be given.
    pub async fn get_to_decide(
        &self,
        decider: &User,
        id: &str,
        decision: Decision<'_>,
    ) -> Result<Request, AccountError> {
        let request = self.get_for(decider, id).await?;
        if !self.list_deciders(&request).await?.contains(&decider.id) {
            return Err(AccountError::Refused(
                "someone else decides on it".to_owned(),
            ));
        }
        decision.find_time(&request.wish)?;
        if request.status != RequestStatus::Pending {
            return Err(get_decided());
        }
        Ok(request)
    }

    /// Grants a request, which gives the user what they asked for or another time, or declines it.
    ///
    /// # Errors
    ///
    /// Fails if it is no concern of the one who decides, if they made it and may not decide, if it is decided already, if
    /// what it asks for cannot be given, or if time is given to one that asks for none.
    pub async fn decide(
        &self,
        decider: &User,
        id: &str,
        decision: Decision<'_>,
    ) -> Result<Request, AccountError> {
        let request = self.get_to_decide(decider, id, decision).await?;
        let time = decision.find_time(&request.wish)?;
        let status = if decision.is_granted {
            RequestStatus::Granted
        } else {
            RequestStatus::Declined
        };
        let mut transaction = self.db.begin().await?;
        let decided = Some((decider, decision.answer));
        end(&mut transaction, id, status, decided, time).await?;
        if decision.is_granted {
            grant(&mut transaction, &request, time.unwrap_or_default()).await?;
        }
        transaction.commit().await?;
        self.get_for(decider, id).await
    }

    /// Takes back a request that a user made.
    ///
    /// # Errors
    ///
    /// Fails if they made no such request, or if it is decided already.
    pub async fn withdraw(&self, user: &User, id: &str) -> Result<(), AccountError> {
        if self.get_for(user, id).await?.user_id != user.id {
            return Err(AccountError::Refused(
                "only the one who asked may take it back".to_owned(),
            ));
        }
        let mut transaction = self.db.begin().await?;
        end(&mut transaction, id, RequestStatus::Withdrawn, None, None).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Deletes the requests that ended before a time.
    ///
    /// # Errors
    ///
    /// Fails if the database does.
    pub async fn delete_ended(&self, before: DateTime<Utc>) -> Result<(), AccountError> {
        sqlx::query("DELETE FROM requests WHERE decided_at < $1")
            .bind(to_millis(before))
            .execute(self.db.pool())
            .await?;
        Ok(())
    }

    /// Checks that the project or the device a wish is about is there for the user.
    async fn check_subject(&self, user: &User, wish: &Wish) -> Result<(), AccountError> {
        match wish {
            Wish::NewProject { .. } => Ok(()),
            Wish::Time { project_id, .. }
            | Wish::Storage { project_id, .. }
            | Wish::Pulses { project_id } => {
                self.projects.get_for(user, project_id).await.map(drop)
            }
            Wish::Membership { project_id } => {
                if self.projects.get(project_id).await?.is_personal {
                    return Err(AccountError::NotFound("project"));
                }
                if self.projects.is_member(project_id, &user.id).await? {
                    return Err(AccountError::Conflict(
                        "you are a member of the project already".to_owned(),
                    ));
                }
                Ok(())
            }
            Wish::Calibration { device } => {
                let found = sqlx::query("SELECT 1 FROM devices WHERE name = $1").bind(device);
                if found.fetch_optional(self.db.pool()).await?.is_none() {
                    return Err(AccountError::NotFound("device"));
                }
                if self.calibrators.may_calibrate(&user.id, device).await? {
                    return Err(AccountError::Conflict(format!(
                        "you may book {device} for calibration already"
                    )));
                }
                Ok(())
            }
            Wish::Booking(_) => Err(AccountError::Invalid(
                "book the device, which asks for the approval".to_owned(),
            )),
        }
    }
}

/// Writes down what a user asks for, and returns the id of the request.
async fn insert(
    transaction: &mut Transaction<'static, Any>,
    user_id: &str,
    wish: &Wish,
    reason: &str,
) -> Result<String, AccountError> {
    let (name, description) = match wish {
        Wish::NewProject {
            name, description, ..
        } => (Some(name.as_str()), Some(description.as_str())),
        _ => (None, None),
    };
    let is_encrypted = matches!(
        wish,
        Wish::NewProject {
            is_encrypted: true,
            ..
        }
    );
    let booking = wish.booking();
    let twin_of = match wish.device() {
        Some(device) => find_twin_of(transaction, device).await?,
        None => None,
    };
    let id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO requests (id, user_id, kind, project_id, name, description, qpu_us, file_bytes, reason, status, \
         created_at, device, booking_id, starts_at, ends_at, is_encrypted, twin_of) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'pending', $10, $11, $12, $13, $14, $15, $16)",
    )
    .bind(&id)
    .bind(user_id)
    .bind(wish.kind())
    .bind(wish.project_id())
    .bind(name)
    .bind(description)
    .bind(wish.qpu_seconds().map(to_microseconds))
    .bind(wish.file_bytes())
    .bind(reason)
    .bind(to_millis(Utc::now()))
    .bind(wish.device())
    .bind(booking.map(|booking| booking.booking_id.as_str()))
    .bind(booking.map(|booking| to_millis(booking.starts_at)))
    .bind(booking.map(|booking| to_millis(booking.ends_at)))
    .bind(i64::from(is_encrypted))
    .bind(twin_of)
    .execute(&mut **transaction)
    .await?;
    Ok(id)
}

/// Finds the name of the real device, if a device is the digital twin of one.
async fn find_twin_of(
    transaction: &mut Transaction<'static, Any>,
    device: &str,
) -> Result<Option<String>, AccountError> {
    let properties: Option<Option<String>> =
        sqlx::query_scalar("SELECT properties FROM devices WHERE name = $1")
            .bind(device)
            .fetch_optional(&mut **transaction)
            .await?;
    let properties: Value = properties
        .flatten()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    Ok(properties["twin_of"].as_str().map(str::to_owned))
}

/// Refuses a user who asked for too much today.
async fn check_number(
    transaction: &mut Transaction<'static, Any>,
    user: &User,
) -> Result<(), AccountError> {
    // Changes nothing, but another request of the user waits until this one is counted.
    sqlx::query("UPDATE users SET is_active = is_active WHERE id = $1")
        .bind(&user.id)
        .execute(&mut **transaction)
        .await?;
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM requests WHERE user_id = $1 AND created_at > $2")
            .bind(&user.id)
            .bind(to_millis(Utc::now() - TimeDelta::days(1)))
            .fetch_one(&mut **transaction)
            .await?;
    if count >= MAX_A_DAY {
        return Err(AccountError::Conflict(format!(
            "you have made {MAX_A_DAY} requests in a day: wait until tomorrow"
        )));
    }
    Ok(())
}

/// Refuses a user who asks for the same again.
async fn check_is_new(
    transaction: &mut Transaction<'static, Any>,
    user: &User,
    wish: &Wish,
) -> Result<(), AccountError> {
    let same: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM requests WHERE user_id = $1 AND kind = $2 AND status = 'pending' \
         AND COALESCE(project_id, '') = $3 AND COALESCE(name, '') = $4 AND COALESCE(device, '') = $5",
    )
    .bind(&user.id)
    .bind(wish.kind())
    .bind(wish.project_id().unwrap_or_default())
    .bind(wish.new_name().unwrap_or_default())
    .bind(wish.device().unwrap_or_default())
    .fetch_one(&mut **transaction)
    .await?;
    if same > 0 {
        return Err(AccountError::Conflict(
            "you have asked for that already".to_owned(),
        ));
    }
    Ok(())
}

/// Ends a request that is pending, so that no one else can.
async fn end(
    transaction: &mut Transaction<'static, Any>,
    id: &str,
    status: RequestStatus,
    decision: Option<(&User, &str)>,
    time: Option<f64>,
) -> Result<(), AccountError> {
    let ended = sqlx::query(
        "UPDATE requests SET status = $1, decided_by = $2, answer = $3, decided_at = $4, granted_us = $5 \
         WHERE id = $6 AND status = 'pending'",
    )
    .bind(status.name())
    .bind(decision.map(|(decider, _)| decider.id.as_str()))
    .bind(decision.map(|(_, answer)| answer))
    .bind(to_millis(Utc::now()))
    .bind(time.map(to_microseconds))
    .bind(id)
    .execute(&mut **transaction)
    .await?;
    if ended.rows_affected() == 0 {
        return Err(get_decided());
    }
    Ok(())
}

/// What one is told who decides on a request that has ended.
fn get_decided() -> AccountError {
    AccountError::Conflict("the request is decided already, or was taken back".to_owned())
}

/// Gives a user what they asked for, with the time if it is about time.
async fn grant(
    transaction: &mut Transaction<'static, Any>,
    request: &Request,
    qpu_seconds: f64,
) -> Result<(), AccountError> {
    match &request.wish {
        Wish::NewProject {
            name,
            description,
            is_encrypted,
            ..
        } => {
            let project_id = insert_project(
                transaction,
                name,
                description,
                &request.user_id,
                qpu_seconds,
                false,
            )
            .await?;
            if *is_encrypted {
                await_encryption(transaction, &project_id).await?;
            }
            sqlx::query("UPDATE requests SET project_id = $1 WHERE id = $2")
                .bind(project_id)
                .bind(&request.id)
                .execute(&mut **transaction)
                .await?;
        }
        Wish::Time { project_id, .. } => {
            sqlx::query("UPDATE projects SET qpu_us = qpu_us + $1 WHERE id = $2")
                .bind(to_microseconds(qpu_seconds))
                .bind(project_id)
                .execute(&mut **transaction)
                .await?;
        }
        Wish::Storage { project_id, bytes } => {
            sqlx::query(
                "UPDATE projects SET extra_file_bytes = extra_file_bytes + $1 WHERE id = $2",
            )
            .bind(bytes)
            .bind(project_id)
            .execute(&mut **transaction)
            .await?;
        }
        Wish::Pulses { project_id } => {
            sqlx::query("UPDATE projects SET is_pulse_allowed = 1 WHERE id = $1")
                .bind(project_id)
                .execute(&mut **transaction)
                .await?;
        }
        Wish::Membership { project_id } => {
            insert_member(&mut **transaction, project_id, &request.user_id).await?;
        }
        Wish::Calibration { device } => {
            insert_calibrator(transaction, &request.user_id, device).await?;
        }
        // The runner of the device has approved it, which keeps the booking.
        Wish::Booking(_) => {}
    }
    Ok(())
}

/// A request from its row.
fn read_request(row: &AnyRow) -> Result<Request, sqlx::Error> {
    let kind: String = row.try_get("kind")?;
    let status: String = row.try_get("status")?;
    let name: Option<String> = row.try_get("name")?;
    let project_name: Option<String> = row.try_get("project_name")?;
    let decided_at: Option<i64> = row.try_get("decided_at")?;
    let granted_us: Option<i64> = row.try_get("granted_us")?;
    Ok(Request {
        id: row.try_get("id")?,
        user_id: row.try_get("user_id")?,
        email: row.try_get("email")?,
        wish: read_wish(row, &kind)?,
        twin_of: row.try_get("twin_of")?,
        project_id: row.try_get("project_id")?,
        project_name: project_name.or(name).unwrap_or_default(),
        reason: row.try_get("reason")?,
        status: RequestStatus::from_name(&status).ok_or_else(|| spoiled("status"))?,
        answer: row.try_get("answer")?,
        created_at: from_millis(row.try_get("created_at")?),
        decided_at: decided_at.map(from_millis),
        decided_by: row.try_get("decider_email")?,
        granted_qpu_seconds: granted_us.map(to_seconds),
    })
}

/// What a row asks for, whose kind is known.
fn read_wish(row: &AnyRow, kind: &str) -> Result<Wish, sqlx::Error> {
    let get_seconds = || row.try_get("qpu_us").map(to_seconds);
    match kind {
        "new-project" => Ok(Wish::NewProject {
            name: row.try_get("name")?,
            description: row.try_get("description")?,
            qpu_seconds: get_seconds()?,
            is_encrypted: row.try_get::<i64, _>("is_encrypted")? != 0,
        }),
        "time" => Ok(Wish::Time {
            project_id: row.try_get("project_id")?,
            qpu_seconds: get_seconds()?,
        }),
        "storage" => Ok(Wish::Storage {
            project_id: row.try_get("project_id")?,
            bytes: row.try_get("file_bytes")?,
        }),
        "pulses" => Ok(Wish::Pulses {
            project_id: row.try_get("project_id")?,
        }),
        "membership" => Ok(Wish::Membership {
            project_id: row.try_get("project_id")?,
        }),
        "calibration" => Ok(Wish::Calibration {
            device: row.try_get("device")?,
        }),
        "booking" => Ok(Wish::Booking(BookingWish {
            device: row.try_get("device")?,
            booking_id: row.try_get("booking_id")?,
            project_id: row.try_get("project_id")?,
            starts_at: from_millis(row.try_get("starts_at")?),
            ends_at: from_millis(row.try_get("ends_at")?),
        })),
        _ => Err(spoiled("kind")),
    }
}

/// The error of a column with something that this program did not write.
fn spoiled(column: &str) -> sqlx::Error {
    sqlx::Error::ColumnDecode {
        index: column.to_owned(),
        source: "it is nothing that a cloud writes".into(),
    }
}
