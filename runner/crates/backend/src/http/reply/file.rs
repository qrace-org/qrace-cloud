// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! A file answered as Starlette's `FileResponse` answers one, with its ranges

use std::fs::Metadata;
use std::io::SeekFrom;
use std::path::Path;
use std::time::UNIX_EPOCH;

use axum::body::{Body, Bytes};
use axum::http::StatusCode;
use futures_util::stream::{self, Stream, StreamExt};
use md5::{Digest, Md5};
use qrace_backend_config::pyjson::float_repr;
use rand::Rng;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use crate::http::reply::{ApiError, Reply};
use crate::http::request::Request;

/// The most bytes of a file read at once
const CHUNK: u64 = 64 * 1024;
/// A request for more ranges than this gets the whole file
const MAX_RANGES: usize = 100;
const CONTENT_TYPE: &str = "application/octet-stream";

/// Why a `Range` header gives no ranges to answer with
enum RangeError {
    Malformed(&'static str),
    Unsatisfiable,
}

/// What says which version of a file a response is of
struct Version {
    last_modified: String,
    etag: String,
}

/// What of a file a response carries
struct Content {
    status: StatusCode,
    content_type: String,
    length: u64,
    body: Body,
    content_range: Option<String>,
}

/// Answers with the file, or the ranges of it that the request asks for
pub(crate) async fn respond(path: &Path, request: &Request) -> Result<Reply, ApiError> {
    let metadata = tokio::fs::metadata(path).await?;
    if !metadata.is_file() {
        return Err(ApiError::Unexpected(format!(
            "File at path {} is not a file.",
            path.display()
        )));
    }
    let size = metadata.len();
    let version = read_version(&metadata)?;
    let ranges = match read_asked_ranges(request, &version, size) {
        Ok(ranges) => ranges,
        Err(error) => return Ok(get_range_refusal(error, size)),
    };
    let content = get_content(path, &ranges, size);
    let mut reply = Reply::new(content.status, &content.content_type, content.body)
        .header("accept-ranges", "bytes")
        .header("content-length", content.length.to_string())
        .header("last-modified", version.last_modified)
        .header("etag", version.etag);
    if let Some(content_range) = content.content_range {
        reply = reply.header("content-range", content_range);
    }
    Ok(reply)
}

/// When the file was last written, and the tag Starlette makes of that and its size
fn read_version(metadata: &Metadata) -> std::io::Result<Version> {
    let modified = metadata.modified()?;
    let since_epoch = modified.duration_since(UNIX_EPOCH).unwrap_or_default();
    // as CPython computes st_mtime
    let mtime = since_epoch.as_secs() as f64 + 1e-9 * f64::from(since_epoch.subsec_nanos());
    let digest = Md5::digest(format!("{}-{}", float_repr(mtime), metadata.len()));
    Ok(Version {
        last_modified: httpdate::fmt_http_date(modified),
        etag: format!("\"{}\"", to_hex(&digest)),
    })
}

/// The ranges the request asks for, none for the whole file, as for a file changed since
/// the client's copy
fn read_asked_ranges(
    request: &Request,
    version: &Version,
    size: u64,
) -> Result<Vec<(u64, u64)>, RangeError> {
    let Some(header) = request.header("range") else {
        return Ok(Vec::new());
    };
    if let Some(condition) = request.header("if-range")
        && condition != version.last_modified
        && condition != version.etag
    {
        return Ok(Vec::new());
    }
    parse_ranges(&header, size)
}

/// The answer to ranges that cannot be served
fn get_range_refusal(error: RangeError, size: u64) -> Reply {
    match error {
        RangeError::Malformed(message) => Reply::text(StatusCode::BAD_REQUEST, message),
        RangeError::Unsatisfiable => Reply::text(StatusCode::RANGE_NOT_SATISFIABLE, "")
            .header("content-range", format!("bytes */{size}")),
    }
}

/// The whole file for no range, the range for one, and a multipart body for several
fn get_content(path: &Path, ranges: &[(u64, u64)], size: u64) -> Content {
    match ranges {
        [] => Content {
            status: StatusCode::OK,
            content_type: CONTENT_TYPE.to_owned(),
            length: size,
            body: Body::from_stream(stream_file(path, 0, size)),
            content_range: None,
        },
        &[(start, end)] => Content {
            status: StatusCode::PARTIAL_CONTENT,
            content_type: CONTENT_TYPE.to_owned(),
            length: end - start,
            body: Body::from_stream(stream_file(path, start, end)),
            content_range: Some(format!("bytes {start}-{}/{size}", end - 1)),
        },
        several => get_multipart_content(path, several, size),
    }
}

/// The bytes as lowercase hex digits, two a byte
fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The ranges a `Range` header asks of a file of the size, merged where they overlap
fn parse_ranges(header: &str, size: u64) -> Result<Vec<(u64, u64)>, RangeError> {
    let (units, ranges) = header
        .split_once('=')
        .ok_or(RangeError::Malformed("Malformed range header."))?;
    if !units.trim().eq_ignore_ascii_case("bytes") {
        return Err(RangeError::Malformed("Only support bytes range"));
    }
    if ranges.split(',').count() > MAX_RANGES {
        return Ok(Vec::new());
    }
    let asked = check_ranges(parse_bounds(ranges, size as i64), size as i64)?;
    Ok(merge_ranges(asked))
}

/// The bytes of the file from `start` to before `end`, a chunk at a time
fn stream_file(
    path: &Path,
    start: u64,
    end: u64,
) -> impl Stream<Item = std::io::Result<Bytes>> + Send + use<> {
    // `use<>`: the stream borrows nothing, as it owns its copy of the path
    let path = path.to_owned();
    // like a Python generator: each step is given the open file and the offset reached, and
    // yields a chunk with what the next step is given, or `None` to end
    stream::try_unfold((None::<File>, start), move |(file, at)| {
        let path = path.clone();
        async move {
            if at >= end {
                return Ok(None);
            }
            let mut file = match file {
                Some(file) => file,
                None => {
                    let mut file = File::open(&path).await?;
                    file.seek(SeekFrom::Start(at)).await?;
                    file
                }
            };
            let mut chunk = vec![0; CHUNK.min(end - at) as usize];
            let read = file.read(&mut chunk).await?;
            if read == 0 {
                return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof));
            }
            chunk.truncate(read);
            Ok(Some((Bytes::from(chunk), (Some(file), at + read as u64))))
        }
    })
}

/// A `multipart/byteranges` body of the ranges
fn get_multipart_content(path: &Path, ranges: &[(u64, u64)], size: u64) -> Content {
    let boundary = to_hex(&rand::thread_rng().r#gen::<[u8; 13]>());
    let mut length = 0;
    // each `chain` makes a stream of a new type, which `boxed` hides so that one variable can
    // hold them all
    let mut body = stream::empty().boxed();
    for &(start, end) in ranges {
        let header = format!(
            "--{boundary}\r\nContent-Type: {CONTENT_TYPE}\r\nContent-Range: bytes \
             {start}-{}/{size}\r\n\r\n",
            end - 1
        );
        length += header.len() as u64 + (end - start) + 2;
        body = body
            .chain(stream_text(header))
            .chain(stream_file(path, start, end))
            .chain(stream_text("\r\n".to_owned()))
            .boxed();
    }
    let last = format!("--{boundary}--");
    length += last.len() as u64;
    Content {
        status: StatusCode::PARTIAL_CONTENT,
        content_type: format!("multipart/byteranges; boundary={boundary}"),
        length,
        body: Body::from_stream(body.chain(stream_text(last))),
        content_range: None,
    }
}

/// The start and the end of each range that can be read, the end not included
fn parse_bounds(ranges: &str, size: i64) -> Vec<(i64, i64)> {
    let number = |text: &str| text.parse::<i64>().ok();
    ranges
        .split(',')
        .filter_map(|part| {
            let (start, end) = part.trim().split_once('-')?;
            let (start, end) = (start.trim(), end.trim());
            if start.is_empty() {
                Some(((size - number(end)?).max(0), size))
            } else if end.is_empty() {
                Some((number(start)?, size))
            } else {
                let end = number(end)?;
                Some((number(start)?, if end < size { end + 1 } else { size }))
            }
        })
        .collect()
}

/// Refuses ranges that are none, outside the file or backwards
fn check_ranges(ranges: Vec<(i64, i64)>, size: i64) -> Result<Vec<(u64, u64)>, RangeError> {
    if ranges.is_empty() {
        return Err(RangeError::Malformed(
            "Range header: range must be requested",
        ));
    }
    if ranges.iter().any(|(start, _)| !(0..size).contains(start)) {
        return Err(RangeError::Unsatisfiable);
    }
    if ranges.iter().any(|(start, end)| start >= end) {
        return Err(RangeError::Malformed(
            "Range header: start must be less than end",
        ));
    }
    Ok(ranges
        .iter()
        .map(|(start, end)| (*start as u64, *end as u64))
        .collect())
}

/// The ranges in order, those that overlap made one
fn merge_ranges(mut ranges: Vec<(u64, u64)>) -> Vec<(u64, u64)> {
    ranges.sort_unstable();
    let mut merged: Vec<(u64, u64)> = Vec::new();
    for (start, end) in ranges {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

/// The text as a stream, to chain with the streams of a file's ranges
fn stream_text(text: String) -> impl Stream<Item = std::io::Result<Bytes>> + Send {
    stream::iter([Ok(Bytes::from(text))])
}
