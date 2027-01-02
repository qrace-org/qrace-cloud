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

//! What changes, told to a user while they look.

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::State;
use axum::response::Sse;
use axum::response::sse::{Event, KeepAlive};
use chrono::{DateTime, Utc};
use futures_util::Stream;
use futures_util::stream;
use serde::Serialize;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::broadcast::{self, Receiver};
use tokio::sync::watch;
use tokio::time::{Instant, sleep_until};
use utoipa::ToSchema;

use super::Shared;
use super::caller::Caller;
use super::files::Selection;
use crate::error::{ApiError, ErrorBody};
use crate::services::devices::DeviceError;
use crate::services::jobs::JobNews;

/// How long one connection lasts. A browser opens another, which finds out whether the user may still get in.
const MAX_AGE: Duration = Duration::from_secs(600);
/// How many a user may have open, as each window of a browser has one.
const MAX_OPEN: usize = 20;
/// How much news may wait for one who watches.
const MAX_UNSEEN: usize = 256;

/// Something that changed, to be asked for again.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Change {
    /// A job of one's own.
    Job {
        id: String,
    },
    /// There is a new notice, or one was read, taken back or is over.
    Notice,
    Device {
        name: String,
    },
    /// A project that one is a member of, or was until now: what it is, or who is in it.
    Project {
        id: String,
    },
    /// A file of a project that one is a member of.
    File {
        project_id: String,
        /// Left out if several have changed.
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// The revision that it has come to, if it is its content that has changed.
        #[serde(skip_serializing_if = "Option::is_none")]
        revision: Option<i64>,
    },
    /// Someone writes in a file of a project that one is a member of. This one is all there is to know of it.
    Cursor {
        project_id: String,
        file_id: String,
        /// The name of their open page.
        client_id: String,
        /// Who it is.
        email: String,
        /// Left out if they have closed the file.
        #[serde(skip_serializing_if = "Option::is_none")]
        selection: Option<Selection>,
    },
    /// A booking of a device was made, changed or cancelled, or a user was deleted who may have had some.
    Booking {
        /// The name of the device.
        device: String,
    },
    /// Another number of jobs waits for a device.
    Queue {
        /// The name of the device.
        device: String,
    },
    /// So much changed at once that some of it is not told: ask for everything again.
    Everything,
}

/// A change, and the users it concerns.
#[derive(Debug, Clone)]
pub struct News {
    /// All for `None`.
    user_ids: Option<Vec<String>>,
    change: Change,
}

/// How many connections each user has open.
#[derive(Debug)]
pub struct Watchers {
    counts: Arc<Mutex<HashMap<String, usize>>>,
    news: broadcast::Sender<News>,
    last_look: tokio::sync::Mutex<Look>,
}

/// What there was when the cloud last looked for what nobody tells of.
#[derive(Debug)]
struct Look {
    time: DateTime<Utc>,
    /// How many jobs waited for each device.
    queues: HashMap<String, i64>,
}

/// One of the connections of a user, which is counted until this is dropped.
struct Place {
    counts: Arc<Mutex<HashMap<String, usize>>>,
    user_id: String,
}

/// What one connection listens to.
struct Watch {
    user_id: String,
    jobs: Receiver<JobNews>,
    notices: Receiver<Option<String>>,
    devices: Receiver<String>,
    projects_and_bookings: Receiver<News>,
    is_stopping: watch::Receiver<bool>,
    ends_at: Instant,
    _place: Place,
}

/// Tells what changes, as server-sent events, for ten minutes at most. Each has the JSON of a `Change`.
#[utoipa::path(
    get,
    path = "/events",
    tag = "events",
    responses(
        (status = 200, body = Change, content_type = "text/event-stream"),
        (status = 401, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub async fn watch_changes(
    State(shared): State<Arc<Shared>>,
    caller: Caller,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let watch = Watch {
        _place: shared.watchers.take_place(&caller.user.id)?,
        user_id: caller.user.id,
        jobs: shared.jobs.watch(),
        notices: shared.notices.watch(),
        devices: shared.devices.watch(),
        projects_and_bookings: shared.watchers.news.subscribe(),
        is_stopping: shared.is_stopping.subscribe(),
        ends_at: Instant::now() + MAX_AGE,
    };
    let events = stream::unfold(watch, async |mut watch| {
        let change = watch.wait().await?;
        let event = Event::default()
            .json_data(change)
            .expect("a change is plain data");
        Some((Ok(event), watch))
    });
    Ok(Sse::new(events).keep_alive(KeepAlive::default()))
}

impl Default for Watchers {
    fn default() -> Self {
        Self {
            counts: Arc::default(),
            news: broadcast::Sender::new(MAX_UNSEEN),
            last_look: tokio::sync::Mutex::new(Look {
                time: Utc::now(),
                queues: HashMap::new(),
            }),
        }
    }
}

impl Shared {
    /// Tells the members of a project who look that it has changed.
    pub async fn tell_members(&self, project_id: &str) -> Result<(), ApiError> {
        let id = project_id.to_owned();
        self.tell_members_of(project_id, Change::Project { id })
            .await
    }

    /// Tells the members of a project who look of something in it.
    pub async fn tell_members_of(&self, project_id: &str, change: Change) -> Result<(), ApiError> {
        let members = self.projects.list_members(project_id).await?;
        let user_ids = members.into_iter().map(|user| user.id).collect();
        self.watchers.tell(Some(user_ids), change);
        Ok(())
    }

    /// Tells those who look of what changes with time, or by the jobs of others: which announcements are shown, and how many
    /// jobs wait for each device. A fault is logged, and holds up nothing else.
    pub(super) async fn tell_what_changed(&self) {
        let mut last = self.watchers.last_look.lock().await;
        let now = Utc::now();
        match self.notices.tell_of_announcements(last.time, now).await {
            Ok(()) => last.time = now,
            Err(error) => tracing::error!("announcements are not told: {error}"),
        }
        if let Err(error) = self.tell_of_queues(&mut last.queues).await {
            tracing::error!("how many jobs wait is not told: {error}");
        }
        if let Err(error) = self.decline_undecided().await {
            tracing::error!("bookings that nobody has approved are not declined: {error}");
        }
    }

    /// Tells everyone who looks of the devices for which another number of jobs waits than `queues` says, and notes it there.
    async fn tell_of_queues(&self, queues: &mut HashMap<String, i64>) -> Result<(), DeviceError> {
        for device in self.devices.list(|_| false).await? {
            let name = device.properties.name;
            let known = queues.insert(name.clone(), device.waiting_jobs);
            if known.is_some_and(|known| known != device.waiting_jobs) {
                self.watchers.tell_of_queue(&name);
            }
        }
        Ok(())
    }
}

impl Watchers {
    /// Tells these users, if they look, that a project has changed.
    pub fn tell_of_project(&self, id: &str, user_ids: Vec<String>) {
        self.tell(Some(user_ids), Change::Project { id: id.to_owned() });
    }

    /// Tells everyone who looks that the bookings of a device have changed.
    pub fn tell_of_booking(&self, device: &str) {
        let device = device.to_owned();
        self.tell(None, Change::Booking { device });
    }

    /// Tells everyone who looks that another number of jobs waits for a device.
    fn tell_of_queue(&self, device: &str) {
        let device = device.to_owned();
        self.tell(None, Change::Queue { device });
    }

    /// Tells those who look of a change that concerns them.
    fn tell(&self, user_ids: Option<Vec<String>>, change: Change) {
        // It fails if nobody watches.
        let _ = self.news.send(News { user_ids, change });
    }

    /// Takes one of the places that a user has for watching.
    fn take_place(&self, user_id: &str) -> Result<Place, ApiError> {
        let mut counts = self.counts.lock().expect("no holder of the lock panics");
        let count = counts.entry(user_id.to_owned()).or_default();
        if *count >= MAX_OPEN {
            return Err(ApiError::Conflict(format!(
                "you watch from {MAX_OPEN} places already"
            )));
        }
        *count += 1;
        Ok(Place {
            counts: self.counts.clone(),
            user_id: user_id.to_owned(),
        })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut counts = self.counts.lock().expect("no holder of the lock panics");
        if let Some(count) = counts.get_mut(&self.user_id) {
            *count -= 1;
            if *count == 0 {
                counts.remove(&self.user_id);
            }
        }
    }
}

impl Watch {
    /// Waits for the next change that concerns the user. `None` ends the connection.
    async fn wait(&mut self) -> Option<Change> {
        loop {
            let heard = tokio::select! {
                () = sleep_until(self.ends_at) => return None,
                _ = self.is_stopping.wait_for(|is_stopping| *is_stopping) => return None,
                news = self.jobs.recv() => news.map(|news| {
                    (news.user_id == self.user_id).then_some(Change::Job { id: news.job_id })
                }),
                news = self.notices.recv() => news.map(|user_id| {
                    user_id.is_none_or(|user_id| user_id == self.user_id).then_some(Change::Notice)
                }),
                news = self.devices.recv() => news.map(|name| Some(Change::Device { name })),
                news = self.projects_and_bookings.recv() => news.map(|news| {
                    let is_theirs = |user_ids: Vec<String>| user_ids.contains(&self.user_id);
                    news.user_ids.is_none_or(is_theirs).then_some(news.change)
                }),
            };
            match heard {
                Ok(Some(change)) => return Some(change),
                Ok(None) => {}
                Err(RecvError::Lagged(_)) => return Some(Change::Everything),
                Err(RecvError::Closed) => return None,
            }
        }
    }
}
