// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! What a job measured, which people read while its device still sends it.

use std::io;
use std::os::unix::fs::FileExt;
use std::sync::Arc;

use axum::body::Bytes;
use futures_util::{Stream, stream};
use tokio::fs::File;
use tokio::io::AsyncWriteExt;
use tokio::sync::watch;

use crate::services::devices::{Answer, DeviceError};
use crate::services::jobs::error::JobError;

/// The most that is read of a file at once, in bytes.
const MAX_PIECE: u64 = 256 * 1024;

/// A file that a device sends. Each who reads it begins at its start, and waits at its end for more.
#[derive(Debug, Clone)]
pub struct Download {
    /// The length of the whole file, in bytes.
    pub length: u64,
    // std's, as each who reads is at another place of it.
    file: Arc<std::fs::File>,
    state: watch::Receiver<State>,
}

/// Where a file is written as its device sends it.
#[derive(Debug)]
pub struct Writer {
    file: File,
    length: u64,
    state: watch::Sender<State>,
}

/// How far a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// So many bytes are there.
    Growing(u64),
    Whole,
    Broken,
}

/// Makes a download of a new file, whose length is known, and where to write it.
///
/// # Errors
///
/// Fails if the system has no room for another open file.
pub async fn start(file: File, length: u64) -> Result<(Writer, Download), JobError> {
    let (sender, state) = watch::channel(State::Growing(0));
    let download = Download {
        length,
        file: Arc::new(file.try_clone().await?.into_std().await),
        state,
    };
    let writer = Writer {
        file,
        length,
        state: sender,
    };
    Ok((writer, download))
}

impl Writer {
    /// Writes a file as its device sends it, and has it on the disk then.
    ///
    /// # Errors
    ///
    /// Fails if it cannot be written, or if it breaks off or is longer or shorter than the device said.
    pub async fn write(&mut self, mut answer: Answer) -> Result<(), JobError> {
        let mut written = 0;
        while let Some(piece) = answer.read_piece().await? {
            written += piece.len() as u64;
            if written > self.length {
                break;
            }
            self.file.write_all(&piece).await?;
            // Only what has left tokio's buffer can be read.
            self.file.flush().await?;
            self.state.send_replace(State::Growing(written));
        }
        if written != self.length {
            let reason = "its file has another length than it said".to_owned();
            return Err(DeviceError::Unreadable(reason).into());
        }
        self.file.sync_all().await?;
        Ok(())
    }

    /// Tells those who read the file that it has come to its end.
    pub fn finish(self, is_whole: bool) {
        let end = if is_whole {
            State::Whole
        } else {
            State::Broken
        };
        self.state.send_replace(end);
    }
}

impl Download {
    /// Whether the device sent no more before the file was whole.
    #[must_use]
    pub fn is_broken(&self) -> bool {
        *self.state.borrow() == State::Broken
    }

    /// Waits until the file is whole.
    ///
    /// # Errors
    ///
    /// Fails if it breaks off.
    pub async fn wait(mut self) -> Result<(), DeviceError> {
        let end = self
            .state
            .wait_for(|state| !matches!(state, State::Growing(_)));
        match end.await.as_deref() {
            Ok(State::Whole) => Ok(()),
            _ => Err(DeviceError::Unreadable("its file broke off".to_owned())),
        }
    }

    /// Reads the file piece by piece. An error ends it if the device sends no more, so that a part is not taken for the whole.
    pub fn read(self) -> impl Stream<Item = io::Result<Bytes>> {
        stream::try_unfold((self, 0), async |(mut download, position)| {
            let Some(piece) = download.read_piece(position).await? else {
                return Ok(None);
            };
            let next = position + piece.len() as u64;
            Ok(Some((piece, (download, next))))
        })
    }

    /// Reads the piece at a position, once it is there. None at the end.
    async fn read_piece(&mut self, position: u64) -> io::Result<Option<Bytes>> {
        if position == self.length {
            return Ok(None);
        }
        let is_there = |state: &State| *state != State::Growing(position);
        let written = match self.state.wait_for(is_there).await.as_deref() {
            Ok(State::Growing(written)) => *written,
            Ok(State::Whole) => self.length,
            Ok(State::Broken) | Err(_) => return Err(io::ErrorKind::UnexpectedEof.into()),
        };
        let file = self.file.clone();
        let size = (written - position).min(MAX_PIECE);
        let reading = tokio::task::spawn_blocking(move || {
            let mut piece = vec![0; size as usize];
            file.read_exact_at(&mut piece, position)?;
            Ok(Some(piece.into()))
        });
        reading.await?
    }
}
