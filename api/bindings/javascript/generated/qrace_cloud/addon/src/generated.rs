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
//
// Generated from the abi.json of qrace_cloud by qrace-control-bindgen. Do not edit.

//! The functions of the library for JavaScript, over Node-API.

// What is shared by every ABI is here whole, whether this one uses it or not.
#![allow(dead_code, unused_imports)]
#![allow(clippy::too_many_arguments)]

use std::any::Any;
use std::cell::Cell;
use std::collections::VecDeque;
use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{self, AssertUnwindSafe};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard, TryLockError};
use std::thread;

use napi::bindgen_prelude::{BigInt, Float64ArraySlice, Object, ObjectFinalize};
use napi::bindgen_prelude::{ToNapiValue, TypeName};
use napi::{Env, Error, Result, Status, ValueType, sys};
use napi_derive::napi;

// Links the library, whose functions are declared below as C has them.
use qrace_cloud_ffi as _;

/// What the message of a failure of the library starts with. The rest is JSON: its kind,
/// message, line, column and detail, which `index.js` makes the error of.
const ERROR_MARK: &str = "qrace_cloud-error:";

/// The largest whole number below which JavaScript's numbers hold every whole number.
const MOST_WHOLE_NUMBER: f64 = 9_007_199_254_740_991.0;

/// How many long calls run at once, at the least: as many as Node's pool has threads.
const LEAST_LONG_CALLS: usize = 4;

/// The bytes of stack a long call has: as many as a thread of Node's pool.
const LONG_CALL_STACK_SIZE: usize = 8 * 1024 * 1024;

/// The number of the handle made last.
static LAST_NUMBER: AtomicU64 = AtomicU64::new(0);

/// The long calls that run and those that wait. Everything that starts, queues or ends one
/// locks it.
static LONG_CALLS: Mutex<LongCalls> = Mutex::new(LongCalls {
    waiting: VecDeque::new(),
    running_count: 0,
});

/// What is to free, and how far the freeing has come. `FREES_CHANGED` tells of every change.
static FREES: Mutex<Frees> = Mutex::new(Frees {
    waiting: VecDeque::new(),
    asked_count: 0,
    done_count: 0,
    is_started: false,
});
static FREES_CHANGED: Condvar = Condvar::new();

// A worker has JavaScript of its own, on a thread of its own, which ends before the rest.
thread_local! {
    /// Whether Node was told what to do when the JavaScript of this thread ends.
    static IS_ENDING_HOOKED: Cell<bool> = const { Cell::new(false) };
    /// Whether the JavaScript of this thread is ending: what it lets go of is then freed where
    /// it is let go of, as the thread that frees may not outlive the end.
    static IS_ENDING: Cell<bool> = const { Cell::new(false) };
}

/// What frees the handle a pointer is to.
type Free = unsafe extern "C" fn(*mut c_void);

/// What says how many bytes the handle a pointer is to holds.
type ReadMemory = unsafe extern "C" fn(*mut c_void) -> usize;

/// Something the library keeps and JavaScript points to. It is freed when it is closed, or
/// when JavaScript lets go of it.
pub struct Handle {
    /// Null once freed. A call locks it to write for as long as it uses the handle, or only to
    /// read if other calls may use it at the same time.
    pointer: RwLock<*mut c_void>,
    is_shared: bool,
    is_closed: AtomicBool,
    /// Whether a long call has it for itself. Changed only under the lock of `LONG_CALLS`.
    is_taken: AtomicBool,
    /// How many bytes the library said it holds when it was made; 0 if it does not say.
    memory: i64,
    /// Whether JavaScript's collector counts those bytes as held.
    is_memory_told: AtomicBool,
    /// What a call that takes several handles orders them by to wait for each: see `Holds`.
    /// No two handles have one number, and it never changes.
    number: u64,
    free: Free,
    type_name: &'static str,
}

// SAFETY: the pointer is used under its lock, by one thread at a time unless the library lets
// several, and freed when no other uses it. The library lets that be on another thread than
// made it.
unsafe impl Send for Handle {}
// SAFETY: as above.
unsafe impl Sync for Handle {}

impl Handle {
    /// Closes the handle: now if no call is using it, else when that call returns.
    fn close(&self) {
        self.is_closed.store(true, Ordering::SeqCst);
        self.free_if_closed();
    }

    /// Frees a closed handle that no call is using. Each call does this as it ends, so the last
    /// of them frees it.
    fn free_if_closed(&self) {
        if !self.is_closed.load(Ordering::SeqCst) {
            return;
        }
        if let Ok(mut pointer) = self.pointer.try_write() {
            self.free_pointer(&mut pointer);
        }
    }

    /// Tells JavaScript's collector that the handle holds its bytes, or that it no longer
    /// does. The collector cannot see them, and collects sooner when it knows of many.
    fn tell_memory(&self, env: &Env, is_held: bool) -> Result<()> {
        let was_held = self.is_memory_told.swap(is_held, Ordering::SeqCst);
        if self.memory == 0 || was_held == is_held {
            return Ok(());
        }
        let change = if is_held { self.memory } else { -self.memory };
        env.adjust_external_memory(change)?;
        Ok(())
    }

    /// Leaves the pointer to be freed off the event loop, and null here.
    fn free_pointer(&self, pointer: &mut *mut c_void) {
        if pointer.is_null() {
            return;
        }
        // No call is using the pointer, as the caller holds its lock, and none will: it is
        // null from here on.
        free_off_the_event_loop(Freeing {
            pointer: *pointer,
            free: self.free,
        });
        *pointer = ptr::null_mut();
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let mut pointer = match self.pointer.get_mut() {
            Ok(pointer) => *pointer,
            Err(poisoned) => **poisoned.get_ref(),
        };
        self.free_pointer(&mut pointer);
    }
}

/// A handle in the hands of one call. A close asked for meanwhile is done when this drops.
struct Held<'a> {
    handle: &'a Handle,
    pointer: *mut c_void,
    /// None once the call is done with the handle.
    lock: Option<Lock<'a>>,
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        drop(self.lock.take());
        self.handle.free_if_closed();
    }
}

impl<'a> Held<'a> {
    /// Takes the handle for one call. A call off the event loop waits for a handle in use, and
    /// one on it is refused, unless calls may share the handle.
    fn new(handle: &'a Handle, is_waiting: bool) -> Result<Self> {
        if handle.is_closed.load(Ordering::SeqCst) {
            return Err(get_closed_error(handle));
        }
        let lock = Lock::new(handle, is_waiting)?;
        let held = Held {
            handle,
            pointer: lock.get_pointer(),
            lock: Some(lock),
        };
        // The handle may have been closed while this call waited for it. The call it waited
        // for has then freed it, or this one does as `held` drops.
        if held.pointer.is_null() || handle.is_closed.load(Ordering::SeqCst) {
            return Err(get_closed_error(handle));
        }
        Ok(held)
    }
}

/// The lock of a handle's pointer: for one call alone, or beside others that share it.
enum Lock<'a> {
    Alone(RwLockWriteGuard<'a, *mut c_void>),
    Shared(RwLockReadGuard<'a, *mut c_void>),
}

impl<'a> Lock<'a> {
    fn new(handle: &'a Handle, is_waiting: bool) -> Result<Self> {
        let pointer = &handle.pointer;
        match (handle.is_shared, is_waiting) {
            (true, true) => (pointer.read().map(Lock::Shared))
                .map_err(|error| get_lock_error(handle, error.into())),
            (true, false) => (pointer.try_read().map(Lock::Shared))
                .map_err(|error| get_lock_error(handle, error)),
            (false, true) => (pointer.write().map(Lock::Alone))
                .map_err(|error| get_lock_error(handle, error.into())),
            (false, false) => (pointer.try_write().map(Lock::Alone))
                .map_err(|error| get_lock_error(handle, error)),
        }
    }

    fn get_pointer(&self) -> *mut c_void {
        match self {
            Lock::Alone(pointer) => **pointer,
            Lock::Shared(pointer) => **pointer,
        }
    }
}

/// The handles a call holds, so that none is freed or used by another call under it.
struct Holds<'a> {
    held: Vec<Held<'a>>,
}

impl<'a> Holds<'a> {
    /// Holds every handle given, each with the name of the type it must be, until this drops;
    /// or none if one is refused, as those held by then drop.
    ///
    /// They are taken in the order of their numbers, whatever the order they are given in: two
    /// calls that took the same two handles in opposite orders would wait for each other
    /// without end.
    fn new(given: &[(&'a Option<Arc<Handle>>, &str)], is_waiting: bool) -> Result<Self> {
        let mut handles: Vec<&'a Handle> = Vec::new();
        for (handle, type_name) in given {
            let Some(handle) = handle else {
                continue;
            };
            if handle.type_name != *type_name {
                let message = format!("a {} was passed for a {type_name}", handle.type_name);
                return Err(get_usage_error(message));
            }
            handles.push(handle);
        }
        handles.sort_by_key(|handle| handle.number);
        // A handle passed twice to one call is held once: its lock cannot be taken again.
        handles.dedup_by_key(|handle| handle.number);
        let mut holds = Holds { held: Vec::new() };
        for handle in handles {
            holds.held.push(Held::new(handle, is_waiting)?);
        }
        Ok(holds)
    }

    /// The pointer of a handle this holds; null for no handle.
    fn get_pointer(&self, handle: &Option<Arc<Handle>>) -> *mut c_void {
        if let Some(handle) = handle {
            for held in &self.held {
                if held.handle.number == handle.number {
                    return held.pointer;
                }
            }
        }
        ptr::null_mut()
    }
}

/// A pointer of the library's to free, with what frees it.
struct Freeing {
    pointer: *mut c_void,
    free: Free,
}

// SAFETY: nothing else has the pointer, and the library lets it be freed on another thread
// than made it.
unsafe impl Send for Freeing {}

impl Freeing {
    fn free(self) {
        // SAFETY: the pointer is the library's, not yet freed, and nothing else has it.
        unsafe { (self.free)(self.pointer) };
    }
}

/// The pointers that wait to be freed, on a thread that does nothing else: the library may
/// take long to free one, and the event loop must not wait for it.
struct Frees {
    waiting: VecDeque<Freeing>,
    /// How many were ever left to be freed, and how many of them are.
    asked_count: u64,
    done_count: u64,
    /// Whether the thread that frees is running.
    is_started: bool,
}

/// Locks what several threads change. A thread that broke off with the lock leaves what it
/// held as it was, which is whole between any two steps here.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn free_off_the_event_loop(freeing: Freeing) {
    if IS_ENDING.get() {
        freeing.free();
        return;
    }
    let mut frees = lock(&FREES);
    frees.waiting.push_back(freeing);
    frees.asked_count += 1;
    if !frees.is_started {
        frees.is_started = true;
        thread::spawn(free_what_waits);
    }
    FREES_CHANGED.notify_all();
}

/// Frees each pointer that waits, oldest first, for as long as the addon is loaded.
fn free_what_waits() {
    let mut frees = lock(&FREES);
    loop {
        let Some(freeing) = frees.waiting.pop_front() else {
            frees = wait_for_change(frees);
            continue;
        };
        drop(frees);
        freeing.free();
        frees = lock(&FREES);
        frees.done_count += 1;
        FREES_CHANGED.notify_all();
    }
}

fn wait_for_change(frees: MutexGuard<'static, Frees>) -> MutexGuard<'static, Frees> {
    (FREES_CHANGED.wait(frees)).unwrap_or_else(PoisonError::into_inner)
}

/// Waits until the first `count` pointers left to be freed are freed.
fn wait_for_frees(count: u64) {
    let mut frees = lock(&FREES);
    while frees.done_count < count {
        frees = wait_for_change(frees);
    }
}

/// Has Node free everything that waits before the JavaScript of this thread ends. Node runs
/// the hook on the thread of that JavaScript.
fn free_all_at_the_end(env: &Env) {
    if IS_ENDING_HOOKED.replace(true) {
        return;
    }
    // If Node refuses the hook, what waits when JavaScript ends is not freed: the system
    // takes it back.
    let _ = env.add_env_cleanup_hook((), |()| free_all_now());
}

/// Run when JavaScript loads the addon, on its thread. Other JavaScript may have ended on
/// that thread, as each file of tests does in Deno: this one has not.
#[napi(module_exports)]
pub fn begin(_exports: Object) -> Result<()> {
    IS_ENDING_HOOKED.set(false);
    IS_ENDING.set(false);
    Ok(())
}

fn free_all_now() {
    IS_ENDING.set(true);
    let asked_count = lock(&FREES).asked_count;
    wait_for_frees(asked_count);
}

/// A handle as JavaScript holds it. `index.js` wraps it in the class of its type.
#[napi(custom_finalize)]
pub struct NativeHandle {
    handle: Arc<Handle>,
}

#[napi]
impl NativeHandle {
    #[napi]
    pub fn close(&self, env: &Env) -> Result<()> {
        free_all_at_the_end(env);
        self.handle.close();
        self.handle.tell_memory(env, false)
    }

    /// Has the collector count the bytes the handle holds. `index.js` calls it for a handle
    /// whose library says how many they are.
    #[napi(js_name = "tellMemory")]
    pub fn tell_memory(&self, env: &Env) -> Result<()> {
        self.handle.tell_memory(env, true)
    }

    #[napi(getter, js_name = "isClosed")]
    pub fn is_closed(&self) -> bool {
        self.handle.is_closed.load(Ordering::SeqCst)
    }
}

// What JavaScript no longer holds is let go of here, on the thread of the event loop, and
// freed when the last call that uses it has returned.
impl ObjectFinalize for NativeHandle {
    fn finalize(self, env: Env) -> Result<()> {
        free_all_at_the_end(&env);
        self.handle.tell_memory(&env, false)
    }
}

fn make_handle(
    pointer: *mut c_void,
    free: Free,
    type_name: &'static str,
    is_shared: bool,
    read_memory: Option<ReadMemory>,
) -> NativeHandle {
    let memory = match read_memory {
        // SAFETY: the pointer is to a handle the library just gave, which nothing else has.
        Some(read_memory) if !pointer.is_null() => unsafe { read_memory(pointer) },
        _ => 0,
    };
    let handle = Handle {
        pointer: RwLock::new(pointer),
        is_shared,
        is_closed: AtomicBool::new(false),
        is_taken: AtomicBool::new(false),
        // More bytes than an `i64` counts are told as the most it counts.
        memory: i64::try_from(memory).unwrap_or(i64::MAX),
        is_memory_told: AtomicBool::new(false),
        number: LAST_NUMBER.fetch_add(1, Ordering::SeqCst) + 1,
        free,
        type_name,
    };
    NativeHandle {
        handle: Arc::new(handle),
    }
}

/// The handle behind what JavaScript passed, to keep through a call that outlives it.
fn share(handle: Option<&NativeHandle>) -> Option<Arc<Handle>> {
    handle.map(|native| native.handle.clone())
}

/// What a call's arguments point to, kept until the call has returned.
#[derive(Default)]
struct Arena {
    texts: Vec<CString>,
    // The arrays hold values of many types, so each is kept as a box of any type: nothing
    // reads it again, it is only kept from being freed.
    arrays: Vec<Box<dyn Any>>,
}

impl Arena {
    /// The text as C reads it, or null for none.
    fn text(&mut self, text: &Option<String>) -> Result<*const c_char> {
        let Some(text) = text else {
            return Ok(ptr::null());
        };
        let Ok(copy) = CString::new(text.as_str()) else {
            return Err(get_usage_error("a text has a zero byte in it".to_owned()));
        };
        let pointer = copy.as_ptr();
        self.texts.push(copy);
        Ok(pointer)
    }

    /// A pointer to the values, or null for none: an empty array is passed as null. `T` is
    /// the type of a value, and `'static` says it borrows nothing, as what is kept must not.
    fn array<T: 'static>(&mut self, values: Vec<T>) -> *const T {
        if values.is_empty() {
            return ptr::null();
        }
        // The values stay where they are when the vector that owns them moves.
        let pointer = values.as_ptr();
        self.arrays.push(Box::new(values));
        pointer
    }

    /// A pointer to one value.
    fn value<T: 'static>(&mut self, value: T) -> *const T {
        self.array(vec![value])
    }
}

/// A call that may take long. It runs on a thread of its own, so that neither the event loop
/// nor a thread of Node's pool waits for it, and JavaScript gets a promise of what it returns.
struct LongCall {
    /// The handles it uses. One that calls may not share is used by one long call at a time.
    handles: Vec<Arc<Handle>>,
    /// How many pointers had been left to be freed when it was made. It runs when they are
    /// freed, so that it finds closed what JavaScript closed before it.
    frees_before: u64,
    /// Makes the call and settles the promise. It is boxed as each call is a function of its
    /// own type, and `Send` as it runs on another thread.
    run: Box<dyn FnOnce() + Send>,
}

/// The long calls that wait, oldest first, and how many run.
struct LongCalls {
    waiting: VecDeque<LongCall>,
    running_count: usize,
}

impl LongCall {
    /// Starts `call` off the event loop, when no other long call is using one of `handles`,
    /// and gives the promise of what it returns. `T` is what it returns: something Node-API
    /// can give to JavaScript (`ToNapiValue`) from another thread (`Send`).
    fn start<'env, T>(
        env: &'env Env,
        handles: Vec<Option<Arc<Handle>>>,
        call: impl FnOnce() -> Result<T> + Send + 'static,
    ) -> Result<Object<'env>>
    where
        T: ToNapiValue + Send + 'static,
    {
        // What settles the promise, on the event loop: a function that gives the value.
        type Settle<T> = Box<dyn FnOnce(Env) -> Result<T>>;
        let (deferred, promise) = env.create_deferred::<T, Settle<T>>()?;
        // A call that breaks off is caught, so that it settles its promise and lets go of
        // its handles as any other.
        let run = move || match panic::catch_unwind(AssertUnwindSafe(call)) {
            Ok(Ok(value)) => deferred.resolve(Box::new(move |_| Ok(value))),
            Ok(Err(error)) => deferred.reject(error),
            Err(_) => deferred.reject(get_usage_error("a call broke off".to_owned())),
        };
        let long_call = LongCall {
            // `flatten` leaves out each handle that was not given.
            handles: handles.into_iter().flatten().collect(),
            frees_before: lock(&FREES).asked_count,
            run: Box::new(run),
        };
        let mut long_calls = lock(&LONG_CALLS);
        long_calls.waiting.push_back(long_call);
        start_ready_calls(&mut long_calls);
        Ok(promise)
    }

    /// Whether no long call has a handle of this one for itself.
    fn is_ready(&self) -> bool {
        (self.handles.iter()).all(|handle| !handle.is_taken.load(Ordering::SeqCst))
    }

    fn uses_one_of(&self, numbers: &[u64]) -> bool {
        (self.handles.iter()).any(|handle| numbers.contains(&handle.number))
    }

    /// The numbers of the handles it has for itself while it runs: those calls may not share.
    fn get_numbers_taken(&self) -> Vec<u64> {
        let taken = self.handles.iter().filter(|handle| !handle.is_shared);
        taken.map(|handle| handle.number).collect()
    }

    /// Takes each handle that calls may not share, or lets go of it.
    fn set_handles_taken(&self, is_taken: bool) {
        for handle in &self.handles {
            if !handle.is_shared {
                handle.is_taken.store(is_taken, Ordering::SeqCst);
            }
        }
    }

    /// Makes the call, then starts those that waited for it.
    fn run(self) {
        wait_for_frees(self.frees_before);
        (self.run)();
        let mut long_calls = lock(&LONG_CALLS);
        for handle in &self.handles {
            handle.is_taken.store(false, Ordering::SeqCst);
        }
        long_calls.running_count -= 1;
        start_ready_calls(&mut long_calls);
    }
}

/// Starts each call that waits and whose handles are free, oldest first, while fewer run than
/// may at once. A call that goes on waiting keeps its handles from the calls made after it,
/// so the calls on a handle run in the order they were made.
fn start_ready_calls(long_calls: &mut LongCalls) {
    let most_running = thread::available_parallelism()
        .map_or(LEAST_LONG_CALLS, |count| count.get().max(LEAST_LONG_CALLS));
    let mut awaited = Vec::new();
    let mut still_waiting = VecDeque::new();
    for long_call in std::mem::take(&mut long_calls.waiting) {
        let is_started = long_calls.running_count < most_running
            && long_call.is_ready()
            && !long_call.uses_one_of(&awaited);
        if is_started {
            long_call.set_handles_taken(true);
            long_calls.running_count += 1;
            let thread = thread::Builder::new().stack_size(LONG_CALL_STACK_SIZE);
            (thread.spawn(move || long_call.run()))
                .expect("the system has no thread left for a long call");
        } else {
            awaited.extend(long_call.get_numbers_taken());
            still_waiting.push_back(long_call);
        }
    }
    long_calls.waiting = still_waiting;
}

/// The error of a caller who passed what cannot be passed on to the library.
fn get_usage_error(message: String) -> Error {
    Error::new(Status::InvalidArg, message)
}

fn get_closed_error(handle: &Handle) -> Error {
    get_usage_error(format!("the {} is closed", handle.type_name))
}

/// The error of a call that could not have a handle's lock. `Guard` is what it would have had.
fn get_lock_error<Guard>(handle: &Handle, error: TryLockError<Guard>) -> Error {
    let type_name = handle.type_name;
    get_usage_error(match error {
        TryLockError::WouldBlock => {
            format!("the {type_name} is in use by a call that has not returned")
        }
        TryLockError::Poisoned(_) => format!("a call that used the {type_name} broke off"),
    })
}

/// The error of a call the library refused or failed, for `index.js` to read.
fn get_library_error(
    kind: i32,
    message: Option<String>,
    line: u32,
    column: u32,
    detail: Option<String>,
) -> Error {
    let fields = serde_json::json!({
        "kind": kind,
        "message": message.unwrap_or_default(),
        "line": line,
        "column": column,
        "detail": detail,
    });
    Error::new(Status::GenericFailure, format!("{ERROR_MARK}{fields}"))
}

/// The number JavaScript gave, if it is a whole one from `least` to `most`. JavaScript has
/// one kind of number, so -1 and 1.5 arrive where C takes an unsigned whole number, and
/// would be passed on as 4294967295 and 1.
fn to_whole(name: &str, value: f64, least: f64, most: f64) -> Result<f64> {
    // Neither infinity nor what is not a number has a fraction of 0.
    if value.fract() != 0.0 || value < least || value > most {
        return Err(get_range_error(name, &format!("a whole number from {least} to {most}")));
    }
    Ok(value)
}

// In each function below the cast is exact: the number is whole and in the type's range.

fn to_u8(name: &str, value: f64) -> Result<u8> {
    Ok(to_whole(name, value, 0.0, f64::from(u8::MAX))? as u8)
}

fn to_u16(name: &str, value: f64) -> Result<u16> {
    Ok(to_whole(name, value, 0.0, f64::from(u16::MAX))? as u16)
}

fn to_u32(name: &str, value: f64) -> Result<u32> {
    Ok(to_whole(name, value, 0.0, f64::from(u32::MAX))? as u32)
}

fn to_i32(name: &str, value: f64) -> Result<i32> {
    Ok(to_whole(name, value, f64::from(i32::MIN), f64::from(i32::MAX))? as i32)
}

fn to_usize(name: &str, value: f64) -> Result<usize> {
    Ok(to_whole(name, value, 0.0, MOST_WHOLE_NUMBER)? as usize)
}

fn to_u64(name: &str, value: &BigInt) -> Result<u64> {
    let (is_negative, number, is_exact) = value.get_u64();
    if is_negative || !is_exact {
        return Err(get_range_error(name, "from 0 to 2^64 - 1"));
    }
    Ok(number)
}

fn to_i64(name: &str, value: &BigInt) -> Result<i64> {
    let (number, is_exact) = value.get_i64();
    if !is_exact {
        return Err(get_range_error(name, "from -2^63 to 2^63 - 1"));
    }
    Ok(number)
}

/// A size as JavaScript's number, which is exact up to `MOST_WHOLE_NUMBER`: no array is
/// longer.
fn from_usize(value: usize) -> f64 {
    value as f64
}

fn get_range_error(name: &str, range: &str) -> Error {
    get_usage_error(format!("{name} is not {range}"))
}

/// The value of an enum, if the enum has it. The library must not be given any other.
fn check_enum(type_name: &str, values: &[i32], value: f64) -> Result<i32> {
    match to_i32(type_name, value) {
        Ok(whole) if values.contains(&whole) => Ok(whole),
        _ => Err(get_usage_error(format!("{type_name} has no variant {value}"))),
    }
}

/// The one length of the arrays that share it. An empty array is left out, so only those
/// with values must be as long as each other.
fn get_length(name: &str, lengths: &[usize]) -> Result<usize> {
    let longest = lengths.iter().copied().max().unwrap_or(0);
    for length in lengths {
        if *length != 0 && *length != longest {
            let message = format!("the arrays counted by {name} have {length} and {longest} values");
            return Err(get_usage_error(message));
        }
    }
    Ok(longest)
}

/// Refuses an array that does not fit the place C has for it.
fn check_size(name: &str, length: usize, size: usize, is_exact: bool) -> Result<()> {
    if length > size || (is_exact && length != size) {
        let wanted = if is_exact { "exactly" } else { "at most" };
        let message = format!("{name} takes {wanted} {size} values, not {length}");
        return Err(get_usage_error(message));
    }
    Ok(())
}

/// The numbers of an array that a function gives, which JavaScript gets as a `Float64Array`.
pub struct Floats(Vec<f64>);

impl ToNapiValue for Floats {
    /// Copies the numbers to memory of JavaScript's own. Memory of Rust's would be freed only
    /// when the event loop turns, so a loop that reads many arrays would fill the computer's.
    ///
    /// # Safety
    ///
    /// `env` is the environment of the call that returns the numbers.
    unsafe fn to_napi_value(env: sys::napi_env, floats: Self) -> Result<sys::napi_value> {
        let copy = Float64ArraySlice::copy_from(&Env::from_raw(env), &floats.0)?;
        // SAFETY: the environment is that of the call, as the caller promises.
        unsafe { ToNapiValue::to_napi_value(env, copy) }
    }
}

impl TypeName for Floats {
    fn type_name() -> &'static str {
        "Float64Array"
    }

    fn value_type() -> ValueType {
        ValueType::Object
    }
}

/// A copy of the text C keeps at a pointer, or none for null.
///
/// # Safety
///
/// The pointer is null or to zero-terminated text.
unsafe fn read_text(pointer: *const c_char) -> Option<String> {
    if pointer.is_null() {
        return None;
    }
    // SAFETY: the pointer is to zero-terminated text, as the caller promises.
    let text = unsafe { CStr::from_ptr(pointer) };
    Some(text.to_string_lossy().into_owned())
}

/// A copy of the `count` values C keeps at a pointer: none if the pointer is null.
///
/// # Safety
///
/// The pointer is null or to `count` values.
unsafe fn read_array<T: Copy>(pointer: *const T, count: usize) -> Vec<T> {
    if pointer.is_null() {
        return Vec::new();
    }
    // SAFETY: the pointer is to `count` values, as the caller promises.
    let values = unsafe { std::slice::from_raw_parts(pointer, count) };
    values.to_vec()
}

mod library {
    use std::ffi::{c_char, c_void};

    use super::*;

    unsafe extern "C" {
        pub fn qrace_cloud_call(client: *mut c_void, operation: *const c_char, arguments: *const c_char, answer: *mut *mut c_char) -> i32;
        pub fn qrace_cloud_client_free(client: *mut c_void);
        pub fn qrace_cloud_connect(url: *const c_char, token: *const c_char, client: *mut *mut c_void) -> i32;
        pub fn qrace_cloud_create_token(config: *const c_char, email: *const c_char, is_for_everything: bool, days: u32, token: *mut *mut c_char) -> i32;
        pub fn qrace_cloud_download(client: *mut c_void, operation: *const c_char, arguments: *const c_char, file: *const c_char) -> i32;
        pub fn qrace_cloud_free_string(text: *mut c_char);
        pub fn qrace_cloud_get_version() -> *const c_char;
        pub fn qrace_cloud_last_error_message() -> *const c_char;
        pub fn qrace_cloud_list_operations(operations: *mut *mut c_char) -> i32;
        pub fn qrace_cloud_server_free(server: *mut c_void);
        pub fn qrace_cloud_server_get_url(server: *mut c_void, url: *mut *const c_char) -> i32;
        pub fn qrace_cloud_server_start(config: *const c_char, server: *mut *mut c_void) -> i32;
        pub fn qrace_cloud_server_stop(server: *mut c_void) -> i32;
    }
}

const QRACE_CLOUD_STATUS_VALUES: [i32; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];

fn check(status: i32) -> Result<()> {
    if status == 0 {
        return Ok(());
    }
    // SAFETY: the functions take nothing, and the text they give is the library's and
    // stays until this thread calls it again.
    unsafe {
        let message = read_text(library::qrace_cloud_last_error_message());
        let line = 0;
        let column = 0;
        let detail = None;
        Err(get_library_error(status, message, line, column, detail))
    }
}

/// A copy of a text the library gave away, which is then freed.
///
/// # Safety
///
/// The pointer is null or to a text the library gave away, not yet freed.
unsafe fn take_text(pointer: *mut c_char) -> Option<String> {
    if pointer.is_null() {
        return None;
    }
    // SAFETY: the pointer is to a text of the library's, as the caller promises.
    let text = unsafe { read_text(pointer) };
    // SAFETY: the text is the caller's to free, and is not read after.
    unsafe { library::qrace_cloud_free_string(pointer) };
    text
}

#[napi(js_name = "qraceCloudCall")]
pub fn qrace_cloud_call<'env>(env: &'env Env, client: Option<&NativeHandle>, operation: Option<String>, arguments: Option<String>) -> Result<Object<'env>> {
    let client = share(client);
    let handles = vec![client.clone()];
    LongCall::start(env, handles, move || call_qrace_cloud_call(client, operation, arguments, true))
}

fn call_qrace_cloud_call(client: Option<Arc<Handle>>, operation: Option<String>, arguments: Option<String>, is_waiting: bool) -> Result<Option<String>> {
    let arena = &mut Arena::default();
    let holds = Holds::new(&[(&client, "QraceCloudClient")], is_waiting)?;
    let client_native = holds.get_pointer(&client);
    let operation_native = arena.text(&operation)?;
    let arguments_native = arena.text(&arguments)?;
    let mut answer_native: *mut c_char = ptr::null_mut();
    // SAFETY: each pointer is null or to what lives until the call returns, as the library asks.
    let status = unsafe { library::qrace_cloud_call(client_native, operation_native, arguments_native, &mut answer_native) };
    check(status)?;
    // SAFETY: the library wrote this, so its pointers are null or to what it says they are.
    let answer_read = unsafe { take_text(answer_native) };
    Ok(answer_read)
}

#[napi(js_name = "qraceCloudConnect")]
pub fn qrace_cloud_connect(url: Option<String>, token: Option<String>) -> Result<NativeHandle> {
    call_qrace_cloud_connect(url, token)
}

fn call_qrace_cloud_connect(url: Option<String>, token: Option<String>) -> Result<NativeHandle> {
    let arena = &mut Arena::default();
    let url_native = arena.text(&url)?;
    let token_native = arena.text(&token)?;
    let mut client_native: *mut c_void = ptr::null_mut();
    // SAFETY: each pointer is null or to what lives until the call returns, as the library asks.
    let status = unsafe { library::qrace_cloud_connect(url_native, token_native, &mut client_native) };
    check(status)?;
    let client_read = make_handle(client_native, library::qrace_cloud_client_free, "QraceCloudClient", true, None);
    Ok(client_read)
}

#[napi(js_name = "qraceCloudCreateToken")]
pub fn qrace_cloud_create_token<'env>(env: &'env Env, config: Option<String>, email: Option<String>, is_for_everything: bool, days: f64) -> Result<Object<'env>> {
    let handles = vec![];
    LongCall::start(env, handles, move || call_qrace_cloud_create_token(config, email, is_for_everything, days))
}

fn call_qrace_cloud_create_token(config: Option<String>, email: Option<String>, is_for_everything: bool, days: f64) -> Result<Option<String>> {
    let arena = &mut Arena::default();
    let config_native = arena.text(&config)?;
    let email_native = arena.text(&email)?;
    let is_for_everything_native = is_for_everything;
    let days_native = to_u32("days", days)?;
    let mut token_native: *mut c_char = ptr::null_mut();
    // SAFETY: each pointer is null or to what lives until the call returns, as the library asks.
    let status = unsafe { library::qrace_cloud_create_token(config_native, email_native, is_for_everything_native, days_native, &mut token_native) };
    check(status)?;
    // SAFETY: the library wrote this, so its pointers are null or to what it says they are.
    let token_read = unsafe { take_text(token_native) };
    Ok(token_read)
}

#[napi(js_name = "qraceCloudDownload")]
pub fn qrace_cloud_download<'env>(env: &'env Env, client: Option<&NativeHandle>, operation: Option<String>, arguments: Option<String>, file: Option<String>) -> Result<Object<'env>> {
    let client = share(client);
    let handles = vec![client.clone()];
    LongCall::start(env, handles, move || call_qrace_cloud_download(client, operation, arguments, file, true))
}

fn call_qrace_cloud_download(client: Option<Arc<Handle>>, operation: Option<String>, arguments: Option<String>, file: Option<String>, is_waiting: bool) -> Result<()> {
    let arena = &mut Arena::default();
    let holds = Holds::new(&[(&client, "QraceCloudClient")], is_waiting)?;
    let client_native = holds.get_pointer(&client);
    let operation_native = arena.text(&operation)?;
    let arguments_native = arena.text(&arguments)?;
    let file_native = arena.text(&file)?;
    // SAFETY: each pointer is null or to what lives until the call returns, as the library asks.
    let status = unsafe { library::qrace_cloud_download(client_native, operation_native, arguments_native, file_native) };
    check(status)?;
    Ok(())
}

#[napi(js_name = "qraceCloudGetVersion")]
pub fn qrace_cloud_get_version() -> Result<Option<String>> {
    call_qrace_cloud_get_version()
}

fn call_qrace_cloud_get_version() -> Result<Option<String>> {
    // SAFETY: each pointer is null or to what lives until the call returns, as the library asks.
    let returned = unsafe { library::qrace_cloud_get_version() };
    // SAFETY: the library wrote this, so its pointers are null or to what it says they are.
    let read = unsafe { read_text(returned) };
    Ok(read)
}

#[napi(js_name = "qraceCloudListOperations")]
pub fn qrace_cloud_list_operations() -> Result<Option<String>> {
    call_qrace_cloud_list_operations()
}

fn call_qrace_cloud_list_operations() -> Result<Option<String>> {
    let mut operations_native: *mut c_char = ptr::null_mut();
    // SAFETY: each pointer is null or to what lives until the call returns, as the library asks.
    let status = unsafe { library::qrace_cloud_list_operations(&mut operations_native) };
    check(status)?;
    // SAFETY: the library wrote this, so its pointers are null or to what it says they are.
    let operations_read = unsafe { take_text(operations_native) };
    Ok(operations_read)
}

#[napi(js_name = "qraceCloudServerGetUrl")]
pub fn qrace_cloud_server_get_url(server: Option<&NativeHandle>) -> Result<Option<String>> {
    let server = share(server);
    call_qrace_cloud_server_get_url(server, false)
}

fn call_qrace_cloud_server_get_url(server: Option<Arc<Handle>>, is_waiting: bool) -> Result<Option<String>> {
    let holds = Holds::new(&[(&server, "QraceCloudServer")], is_waiting)?;
    let server_native = holds.get_pointer(&server);
    let mut url_native: *const c_char = ptr::null();
    // SAFETY: each pointer is null or to what lives until the call returns, as the library asks.
    let status = unsafe { library::qrace_cloud_server_get_url(server_native, &mut url_native) };
    check(status)?;
    // SAFETY: the library wrote this, so its pointers are null or to what it says they are.
    let url_read = unsafe { read_text(url_native) };
    Ok(url_read)
}

#[napi(js_name = "qraceCloudServerStart")]
pub fn qrace_cloud_server_start<'env>(env: &'env Env, config: Option<String>) -> Result<Object<'env>> {
    let handles = vec![];
    LongCall::start(env, handles, move || call_qrace_cloud_server_start(config))
}

fn call_qrace_cloud_server_start(config: Option<String>) -> Result<NativeHandle> {
    let arena = &mut Arena::default();
    let config_native = arena.text(&config)?;
    let mut server_native: *mut c_void = ptr::null_mut();
    // SAFETY: each pointer is null or to what lives until the call returns, as the library asks.
    let status = unsafe { library::qrace_cloud_server_start(config_native, &mut server_native) };
    check(status)?;
    let server_read = make_handle(server_native, library::qrace_cloud_server_free, "QraceCloudServer", true, None);
    Ok(server_read)
}

#[napi(js_name = "qraceCloudServerStop")]
pub fn qrace_cloud_server_stop<'env>(env: &'env Env, server: Option<&NativeHandle>) -> Result<Object<'env>> {
    let server = share(server);
    let handles = vec![server.clone()];
    LongCall::start(env, handles, move || call_qrace_cloud_server_stop(server, true))
}

fn call_qrace_cloud_server_stop(server: Option<Arc<Handle>>, is_waiting: bool) -> Result<()> {
    let holds = Holds::new(&[(&server, "QraceCloudServer")], is_waiting)?;
    let server_native = holds.get_pointer(&server);
    // SAFETY: each pointer is null or to what lives until the call returns, as the library asks.
    let status = unsafe { library::qrace_cloud_server_stop(server_native) };
    check(status)?;
    Ok(())
}
