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

//! Files that are encrypted in pieces, each by itself, so that one can be read without the others.

use std::io::{self, Read, Seek, SeekFrom, Write};

use zeroize::Zeroizing;

use super::key::{Key, NONCE_BYTES, NotOpened, TAG_BYTES};

/// How much of a file is in each piece but the last one, in bytes.
const PIECE_BYTES: u64 = 64 * 1024;
/// What each piece is longer by once it is encrypted.
const EXTRA_BYTES: u64 = (NONCE_BYTES + TAG_BYTES) as u64;
const SEALED_PIECE_BYTES: u64 = PIECE_BYTES + EXTRA_BYTES;

/// An encrypted file, whose pieces it opens wherever they come from.
#[derive(Debug, Clone)]
pub struct SealedFile {
    key: Key,
    label: String,
    sealed_length: u64,
}

/// Reads what is in an encrypted file, from any place of it, and keeps one piece of it in memory.
#[derive(Debug)]
pub struct SealedReader<R> {
    inner: R,
    file: SealedFile,
    position: u64,
    /// The last one that was opened, and its number.
    piece: Option<(u64, Zeroizing<Vec<u8>>)>,
}

impl SealedFile {
    /// A file of so many encrypted bytes.
    pub(super) fn new(key: Key, label: String, sealed_length: u64) -> Result<Self, NotOpened> {
        let last = match sealed_length % SEALED_PIECE_BYTES {
            0 => SEALED_PIECE_BYTES,
            last => last,
        };
        // Only an empty file has an empty piece.
        let is_possible = last > EXTRA_BYTES || sealed_length == EXTRA_BYTES;
        if sealed_length == 0 || !is_possible {
            return Err(NotOpened);
        }
        Ok(Self {
            key,
            label,
            sealed_length,
        })
    }

    /// How many bytes are in it.
    #[must_use]
    pub fn length(&self) -> u64 {
        self.sealed_length - self.count_pieces() * EXTRA_BYTES
    }

    /// The number of the piece that a byte of the content is in, and its place there.
    #[must_use]
    pub fn find_piece(&self, position: u64) -> (u64, usize) {
        let place = usize::try_from(position % PIECE_BYTES).expect("a piece is short");
        (position / PIECE_BYTES, place)
    }

    /// Where a piece begins among the encrypted bytes, and how many of them it has.
    #[must_use]
    pub fn locate_piece(&self, number: u64) -> (u64, usize) {
        let start = number * SEALED_PIECE_BYTES;
        let size = self.sealed_length.saturating_sub(start);
        let size = usize::try_from(size.min(SEALED_PIECE_BYTES)).expect("a piece is short");
        (start, size)
    }

    /// Opens a piece.
    ///
    /// # Errors
    ///
    /// Fails if it is not the one of that number in this file.
    pub fn open_piece(&self, number: u64, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, NotOpened> {
        let is_last = number + 1 == self.count_pieces();
        let label = label_piece(&self.label, number, is_last);
        self.key.open_bytes(sealed, &label)
    }

    fn count_pieces(&self) -> u64 {
        self.sealed_length.div_ceil(SEALED_PIECE_BYTES)
    }
}

impl<R: Read + Seek> SealedReader<R> {
    /// Reads a file from where its encrypted bytes are.
    pub fn new(inner: R, file: SealedFile) -> Self {
        Self {
            inner,
            file,
            position: 0,
            piece: None,
        }
    }

    /// Opens the piece of a number, unless it is the one that is open.
    fn load_piece(&mut self, number: u64) -> io::Result<&[u8]> {
        if self.piece.as_ref().is_none_or(|(open, _)| *open != number) {
            let (start, size) = self.file.locate_piece(number);
            let mut sealed = vec![0; size];
            self.inner.seek(SeekFrom::Start(start))?;
            self.inner.read_exact(&mut sealed)?;
            let piece = self.file.open_piece(number, &sealed);
            self.piece = Some((number, piece.map_err(io::Error::other)?));
        }
        Ok(self.piece.as_ref().map_or(&[], |(_, piece)| piece))
    }
}

impl<R: Read + Seek> Read for SealedReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        // An empty file has a piece to open as well, which says that it is whole.
        if self.position >= self.file.length().max(1) {
            return Ok(0);
        }
        let (number, place) = self.file.find_piece(self.position);
        let piece = &self.load_piece(number)?[place..];
        let size = piece.len().min(buffer.len());
        buffer[..size].copy_from_slice(&piece[..size]);
        self.position += size as u64;
        Ok(size)
    }
}

impl<R: Read + Seek> Seek for SealedReader<R> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let position = match to {
            SeekFrom::Start(position) => Some(position),
            SeekFrom::End(offset) => self.file.length().checked_add_signed(offset),
            SeekFrom::Current(offset) => self.position.checked_add_signed(offset),
        };
        self.position = position.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.position)
    }
}

/// Encrypts a whole file.
pub(super) fn seal_file(key: &Key, content: &[u8], label: &str) -> Vec<u8> {
    let mut sealed = Vec::with_capacity(content.len() + content.len() / 1024 + 64);
    seal_stream(key, content, &mut sealed, label).expect("the memory takes all");
    sealed
}

/// Encrypts a whole file, and keeps two pieces of it in memory.
pub(super) fn seal_stream(
    key: &Key,
    mut content: impl Read,
    mut sealed: impl Write,
    label: &str,
) -> io::Result<()> {
    let mut piece = take_piece(&mut content)?;
    let mut number = 0;
    loop {
        let next = take_piece(&mut content)?;
        let is_last = next.is_empty();
        sealed.write_all(&key.seal_bytes(&piece, &label_piece(label, number, is_last)))?;
        if is_last {
            return Ok(());
        }
        piece = next;
        number += 1;
    }
}

/// Reads the next piece of a file that is not encrypted. It is empty at the end.
fn take_piece(content: &mut impl Read) -> io::Result<Zeroizing<Vec<u8>>> {
    // All of its room at once, as what a longer one leaves behind is not wiped.
    let size = usize::try_from(PIECE_BYTES).expect("a piece is short");
    let mut piece = Zeroizing::new(Vec::with_capacity(size + 1));
    content.take(PIECE_BYTES).read_to_end(&mut piece)?;
    Ok(piece)
}

/// So no piece can be left out, or put in place of another.
fn label_piece(label: &str, number: u64, is_last: bool) -> String {
    let last = if is_last { ", the last" } else { "" };
    format!("{label}, piece {number}{last}")
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    const LABEL: &str = "a file of ada";
    const PIECE: usize = 64 * 1024;
    const SEALED: usize = PIECE + 40;

    /// Reads a whole file, if it is one.
    fn open(key: &Key, sealed: &[u8]) -> Option<Vec<u8>> {
        let file = SealedFile::new(key.clone(), LABEL.to_owned(), sealed.len() as u64).ok()?;
        let length = file.length();
        let mut content = Vec::new();
        let read = SealedReader::new(Cursor::new(sealed), file).read_to_end(&mut content);
        (read.ok()? as u64 == length).then_some(content)
    }

    #[test]
    fn a_file_of_any_length_opens_whole_and_from_any_place() {
        let key = Key::generate();
        for length in [0, 1, PIECE, PIECE + 1, 3 * PIECE] {
            let content: Vec<u8> = (0..length).map(|place| (place % 251) as u8).collect();

            let sealed = seal_file(&key, &content, LABEL);

            assert!(open(&key, &sealed) == Some(content.clone()), "{length}");
            let file = SealedFile::new(key.clone(), LABEL.to_owned(), sealed.len() as u64);
            let mut reader = SealedReader::new(Cursor::new(&sealed), file.unwrap());
            for back in [length, length / 2, 1.min(length)] {
                let mut rest = Vec::new();
                reader.seek(SeekFrom::End(-(back as i64))).unwrap();
                reader.read_to_end(&mut rest).unwrap();
                assert!(rest == content[length - back..], "{length} {back}");
            }
        }
    }

    #[test]
    fn a_file_whose_pieces_are_others_does_not_open() {
        let key = Key::generate();
        let sealed = seal_file(&key, &[1; 2 * PIECE + 5], LABEL);
        let (first, rest) = sealed.split_at(SEALED);
        let (second, last) = rest.split_at(SEALED);

        for wrong in [
            &[][..],
            &[0; 39],
            &[first, second].concat(),
            &[first, last].concat(),
            &[second, first, last].concat(),
            &[first, second, last, last].concat(),
            &sealed[..sealed.len() - 1],
            &sealed[..2 * SEALED + 40],
        ] {
            assert_eq!(open(&key, wrong), None, "{}", wrong.len());
        }
        assert_eq!(open(&Key::generate(), &sealed), None);
    }
}
