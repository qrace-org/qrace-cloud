// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! Files that are encrypted in pieces, so that one can be read from any of them
//!
//! Each piece is the nonce, then what it holds, encrypted. Its label has its number and whether it is
//! the last, so none can be moved, left out or added. An empty file is one empty piece

use zeroize::Zeroizing;

use crate::libs::crypto::key::{Key, NONCE_BYTES, NotOpened, TAG_BYTES};

/// How much of the file a piece holds, but the last, which may hold less
const PIECE_BYTES: usize = 64 * 1024;
/// How long such a piece is once it is encrypted
const SEALED_PIECE_BYTES: usize = NONCE_BYTES + PIECE_BYTES + TAG_BYTES;

/// Encrypts a whole file. The label says what it is and whose, and is needed to open it
pub(super) fn seal_file(key: &Key, content: &[u8], label: &str) -> Vec<u8> {
    let count = content.len().div_ceil(PIECE_BYTES).max(1);
    let mut sealed = Vec::with_capacity(content.len() + count * (NONCE_BYTES + TAG_BYTES));
    for number in 0..count {
        let start = number * PIECE_BYTES;
        let piece = &content[start..content.len().min(start + PIECE_BYTES)];
        let label = label_piece(label, number, number + 1 == count);
        sealed.extend_from_slice(&key.seal_bytes(piece, &label));
    }
    sealed
}

/// Opens a whole file that [`seal_file`] encrypted with this label
pub(super) fn open_file(
    key: &Key,
    sealed: &[u8],
    label: &str,
) -> Result<Zeroizing<Vec<u8>>, NotOpened> {
    let count = sealed.len().div_ceil(SEALED_PIECE_BYTES).max(1);
    // made as long as it gets, as one that grows leaves copies of itself in memory
    let mut content = Zeroizing::new(Vec::with_capacity(sealed.len()));
    for number in 0..count {
        let start = number * SEALED_PIECE_BYTES;
        let piece = &sealed[start..sealed.len().min(start + SEALED_PIECE_BYTES)];
        let label = label_piece(label, number, number + 1 == count);
        content.extend_from_slice(&key.open_bytes(piece, &label)?);
    }
    Ok(content)
}

/// The label of a piece of a file with the label
fn label_piece(label: &str, number: usize, is_last: bool) -> String {
    let last = if is_last { ", the last" } else { "" };
    format!("{label}, piece {number}{last}")
}
