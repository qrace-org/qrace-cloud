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

//! Many objects in one file, as git sends and keeps them.
//!
//! <https://git-scm.com/docs/pack-format> has the format. An object may be there as its difference from another one, a delta.

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};

use flate2::Compression;
use flate2::bufread::ZlibDecoder;
use flate2::write::ZlibEncoder;
use sha1::{Digest, Sha1};

use super::GitError;
use super::object::{Kind, Object, ObjectId};

const MAGIC: &[u8] = b"PACK";
const HEADER_LENGTH: usize = 12;
const HASH_LENGTH: usize = 20;
/// The numbers of the two kinds of deltas: from an object earlier in the file, and from one by its name.
const OFFSET_DELTA: u8 = 6;
const NAMED_DELTA: u8 = 7;

/// Writes objects into a pack.
pub fn write_pack(objects: &BTreeMap<ObjectId, Object>) -> std::io::Result<Vec<u8>> {
    let count = u32::try_from(objects.len()).map_err(std::io::Error::other)?;
    let mut pack = MAGIC.to_vec();
    pack.extend_from_slice(&2_u32.to_be_bytes());
    pack.extend_from_slice(&count.to_be_bytes());
    for object in objects.values() {
        write_entry_head(&mut pack, get_number(object.kind), object.content.len());
        let mut encoder = ZlibEncoder::new(pack, Compression::default());
        encoder.write_all(&object.content)?;
        pack = encoder.finish()?;
    }
    let hash = Sha1::digest(&pack);
    pack.extend_from_slice(&hash);
    Ok(pack)
}

/// Reads the objects of a pack, unless they have more than `max_bytes` together.
pub fn read_pack(pack: &[u8], max_bytes: usize) -> Result<BTreeMap<ObjectId, Object>, GitError> {
    let end = pack.len().checked_sub(HASH_LENGTH);
    let (body, hash) = pack.split_at(end.ok_or(GitError::Damaged)?);
    let is_pack = body.len() >= HEADER_LENGTH && body.starts_with(MAGIC);
    if !is_pack || Sha1::digest(body)[..] != *hash {
        return Err(GitError::Damaged);
    }
    let mut reader = PackReader {
        bytes: body,
        position: HEADER_LENGTH,
        left: max_bytes,
        objects: BTreeMap::new(),
        ids: HashMap::new(),
    };
    while reader.position < body.len() {
        reader.read_entry()?;
    }
    Ok(reader.objects)
}

/// A pack that is read from its start to its end.
struct PackReader<'a> {
    bytes: &'a [u8],
    position: usize,
    /// How many bytes the objects to come may have together.
    left: usize,
    objects: BTreeMap<ObjectId, Object>,
    /// The ids of the objects, by where they begin.
    ids: HashMap<usize, ObjectId>,
}

impl PackReader<'_> {
    /// Reads the object that is next.
    fn read_entry(&mut self) -> Result<(), GitError> {
        let start = self.position;
        let (number, length) = self.read_entry_head()?;
        let object = match number {
            OFFSET_DELTA => {
                let distance = self.read_distance()?;
                let base = start.checked_sub(distance).and_then(|at| self.ids.get(&at));
                let base = *base.ok_or(GitError::Damaged)?;
                self.read_delta(base, length)?
            }
            NAMED_DELTA => {
                let base = ObjectId::from_bytes(self.take(HASH_LENGTH)?)?;
                self.read_delta(base, length)?
            }
            _ => Object {
                kind: get_kind(number).ok_or(GitError::Damaged)?,
                content: self.inflate(length)?,
            },
        };
        let id = object.compute_id();
        self.ids.insert(start, id);
        self.objects.insert(id, object);
        Ok(())
    }

    /// Reads an object that is there as its difference from another.
    fn read_delta(&mut self, base: ObjectId, length: usize) -> Result<Object, GitError> {
        let delta = self.inflate(length)?;
        let base = self.objects.get(&base).ok_or(GitError::Incomplete)?;
        let content = apply_delta(&base.content, &delta, self.left)?;
        self.left -= content.len();
        Ok(Object {
            kind: base.kind,
            content,
        })
    }

    /// Reads what an object is, and how long it is.
    fn read_entry_head(&mut self) -> Result<(u8, usize), GitError> {
        let first = self.take_byte()?;
        let mut length = usize::from(first & 0b1111);
        if first & 0x80 != 0 {
            length |= self.read_length()? << 4;
        }
        Ok((first >> 4 & 0b111, length))
    }

    /// Reads a number of which each byte has seven bits, the lowest first.
    fn read_length(&mut self) -> Result<usize, GitError> {
        let (length, read) = read_length(&self.bytes[self.position..])?;
        self.position += read;
        Ok(length)
    }

    /// Reads how far before an object its base is. Git writes that in another way than a length.
    fn read_distance(&mut self) -> Result<usize, GitError> {
        let mut byte = self.take_byte()?;
        let mut distance = usize::from(byte & 0x7f);
        while byte & 0x80 != 0 {
            byte = self.take_byte()?;
            if distance >= self.position {
                return Err(GitError::Damaged);
            }
            distance = (distance + 1) << 7 | usize::from(byte & 0x7f);
        }
        Ok(distance)
    }

    /// Unpacks what is next, which has to be as long as was said.
    fn inflate(&mut self, length: usize) -> Result<Vec<u8>, GitError> {
        self.left = self.left.checked_sub(length).ok_or(GitError::TooLarge)?;
        let mut content = Vec::new();
        // One byte more shows what is longer than it says, and has the decoder read to its end.
        let mut decoder = ZlibDecoder::new(&self.bytes[self.position..]).take(length as u64 + 1);
        decoder
            .read_to_end(&mut content)
            .map_err(|_| GitError::Damaged)?;
        if content.len() != length {
            return Err(GitError::Damaged);
        }
        let read = decoder.into_inner().total_in();
        self.position += usize::try_from(read).map_err(|_| GitError::Damaged)?;
        Ok(content)
    }

    /// Takes the next byte.
    fn take_byte(&mut self) -> Result<u8, GitError> {
        Ok(self.take(1)?[0])
    }

    /// Takes the next bytes.
    fn take(&mut self, count: usize) -> Result<&[u8], GitError> {
        let taken = self.bytes.get(self.position..self.position + count);
        self.position += count;
        taken.ok_or(GitError::Damaged)
    }
}

/// Makes an object from another and its difference from that, unless it has more than `max_bytes`.
fn apply_delta(base: &[u8], delta: &[u8], max_bytes: usize) -> Result<Vec<u8>, GitError> {
    let (base_length, read) = read_length(delta)?;
    let delta = &delta[read..];
    let (length, read) = read_length(delta)?;
    if length > max_bytes {
        return Err(GitError::TooLarge);
    }
    let mut steps = delta[read..].iter().copied();
    let mut content = Vec::new();
    while let Some(step) = steps.next() {
        if step & 0x80 != 0 {
            let start = read_bytes(&mut steps, step & 0b1111, 4)?;
            let count = read_bytes(&mut steps, step >> 4 & 0b111, 3)?;
            let count = if count == 0 { 1 << 16 } else { count };
            let copied = base.get(start..start + count).ok_or(GitError::Damaged)?;
            content.extend_from_slice(copied);
        } else {
            let before = content.len();
            content.extend(steps.by_ref().take(step.into()));
            if step == 0 || content.len() - before != usize::from(step) {
                return Err(GitError::Damaged);
            }
        }
        if content.len() > length {
            return Err(GitError::Damaged);
        }
    }
    if content.len() != length || base.len() != base_length {
        return Err(GitError::Damaged);
    }
    Ok(content)
}

/// Reads a number of `count` bytes, the lowest first. Those whose bit is not in `present` are zero, and are left out.
fn read_bytes(
    bytes: &mut impl Iterator<Item = u8>,
    present: u8,
    count: u32,
) -> Result<usize, GitError> {
    let mut number = 0;
    for index in 0..count {
        if present >> index & 1 != 0 {
            number |= usize::from(bytes.next().ok_or(GitError::Damaged)?) << (8 * index);
        }
    }
    Ok(number)
}

/// Reads a number of which each byte has seven bits, the lowest first, and how many bytes it has.
fn read_length(bytes: &[u8]) -> Result<(usize, usize), GitError> {
    let mut length = 0;
    for (index, byte) in bytes.iter().enumerate().take(8) {
        length |= usize::from(byte & 0x7f) << (7 * index);
        if byte & 0x80 == 0 {
            return Ok((length, index + 1));
        }
    }
    Err(GitError::Damaged)
}

/// Writes what an object is, and how long it is.
fn write_entry_head(pack: &mut Vec<u8>, number: u8, length: usize) {
    let mut byte = number << 4 | (length & 0b1111) as u8;
    let mut rest = length >> 4;
    while rest > 0 {
        pack.push(byte | 0x80);
        byte = (rest & 0x7f) as u8;
        rest >>= 7;
    }
    pack.push(byte);
}

/// The number that stands for a kind of object in a pack.
fn get_number(kind: Kind) -> u8 {
    match kind {
        Kind::Commit => 1,
        Kind::Tree => 2,
        Kind::Blob => 3,
        Kind::Tag => 4,
    }
}

/// The kind of object that a number stands for in a pack.
fn get_kind(number: u8) -> Option<Kind> {
    match number {
        1 => Some(Kind::Commit),
        2 => Some(Kind::Tree),
        3 => Some(Kind::Blob),
        4 => Some(Kind::Tag),
        _ => None,
    }
}
