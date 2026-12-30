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
//! What crosses between a caller in C and Rust: texts and handles.

use std::ffi::{CStr, CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;

use crate::error::{Failure, QraceCloudStatus, run};

/// Frees a string the library returned. Null is ignored.
///
/// # Safety
///
/// `text` is null, or a string an output of this library returned that is not yet freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qrace_cloud_free_string(text: *mut c_char) {
    if text.is_null() {
        return;
    }
    // SAFETY: the caller guarantees `text` came from `CString::into_raw` in `put_text`.
    drop(unsafe { CString::from_raw(text) });
}

/// Makes a value, and writes it boxed to `*output`, or null if it cannot be made.
///
/// # Safety
///
/// `output` is null or can be written to.
// `Box` puts the value on the heap, and `into_raw` hands C the pointer to it: C owns it until `free` takes it back.
pub(crate) unsafe fn put<T>(
    output: *mut *mut T,
    name: &str,
    make: impl FnOnce() -> Result<T, Failure>,
) -> QraceCloudStatus {
    // SAFETY: as the caller guarantees.
    unsafe { put_pointer(output, name, || Ok(Box::into_raw(Box::new(make()?)))) }
}

/// Makes a text, and writes it to `*output` as a C string the caller owns, or null if it cannot be made.
///
/// # Safety
///
/// `output` is null or can be written to.
pub(crate) unsafe fn put_text(
    output: *mut *mut c_char,
    name: &str,
    make: impl FnOnce() -> Result<String, Failure>,
) -> QraceCloudStatus {
    let make = || {
        let text = CString::new(make()?);
        let text = text.map_err(|_| Failure::internal(format!("'{name}' holds a zero byte")))?;
        Ok(text.into_raw())
    };
    // SAFETY: as the caller guarantees.
    unsafe { put_pointer(output, name, make) }
}

/// Makes a pointer, and writes it to `*output`, which is null if that fails.
///
/// # Safety
///
/// `output` is null or can be written to.
unsafe fn put_pointer<T>(
    output: *mut *mut T,
    name: &str,
    make: impl FnOnce() -> Result<*mut T, Failure>,
) -> QraceCloudStatus {
    run(|| {
        if output.is_null() {
            return Err(get_null_failure(name));
        }
        // SAFETY: `output` is not null, and the caller guarantees it can be written to.
        unsafe { output.write(ptr::null_mut()) };
        let made = make()?;
        // SAFETY: as above.
        unsafe { output.write(made) };
        Ok(())
    })
}

/// Borrows what a handle holds.
///
/// # Safety
///
/// `handle` is null or a live handle that outlives `'a`.
pub(crate) unsafe fn get<'a, H>(handle: *const H, name: &str) -> Result<&'a H, Failure> {
    // SAFETY: as the caller guarantees.
    unsafe { handle.as_ref() }.ok_or_else(|| get_null_failure(name))
}

/// Frees a handle the library boxed. Null is ignored.
///
/// # Safety
///
/// `handle` is null or a handle that was boxed by this library and not freed before.
pub(crate) unsafe fn free<H>(handle: *mut H) {
    if handle.is_null() {
        return;
    }
    // SAFETY: as the caller guarantees.
    let handle = unsafe { Box::from_raw(handle) };
    // A cloud stops as it drops, and nothing may unwind into the caller.
    let _ = catch_unwind(AssertUnwindSafe(move || drop(handle)));
}

/// A string the caller passes.
///
/// # Safety
///
/// `text` is null or a zero-terminated string that outlives `'a`.
pub(crate) unsafe fn get_text<'a>(text: *const c_char, name: &str) -> Result<&'a str, Failure> {
    // SAFETY: as the caller guarantees.
    unsafe { get_optional_text(text, name) }?.ok_or_else(|| get_null_failure(name))
}

/// A string the caller may pass, or not, as null.
///
/// # Safety
///
/// `text` is null or a zero-terminated string that outlives `'a`.
pub(crate) unsafe fn get_optional_text<'a>(
    text: *const c_char,
    name: &str,
) -> Result<Option<&'a str>, Failure> {
    if text.is_null() {
        return Ok(None);
    }
    // SAFETY: `text` is not null, and the caller guarantees it is a zero-terminated string.
    let text = unsafe { CStr::from_ptr(text) };
    let to_failure = |_| Failure::invalid(format!("'{name}' is not UTF-8 text"));
    text.to_str().map(Some).map_err(to_failure)
}

/// The failure of a null pointer passed as `name`.
fn get_null_failure(name: &str) -> Failure {
    Failure::invalid(format!("'{name}' is null"))
}
