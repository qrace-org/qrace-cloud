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

//! The `qrace-runner` command: its arguments, and what each of its commands does

mod args;
pub mod check_gate_level;
mod job_keys;
mod logs;
pub mod manual;
pub mod provision;
pub mod register;
pub mod serve;
pub mod start;
pub mod twin;
pub mod worker;

pub use args::{
    ApiArgs, CheckArgs, Cli, Command, EnvFiles, InstanceArgs, ProvisionArgs, ProvisionedDevice,
    RegisterArgs, ServeArgs, StartArgs, WorkerArgs, WorkerKind, parse, with_default_command,
};
