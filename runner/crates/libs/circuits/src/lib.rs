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

//! A device's circuits, as the Python backend reads, refuses and compiles them: the pulses of its
//! calibration, the qrace-control device configurations made of them, the limits of its pulse-level
//! jobs and the frames and defcals it publishes.
//!
//! The work on a circuit, [`check_upload`] and [`Compiler::preprocess`], belongs on the threads
//! of a [`CircuitPool`], whose stacks are large enough for any program qrace-control takes.

mod circuit;
mod compile;
mod configuration;
pub mod defcals;
mod device;
mod document;
mod frame;
pub mod gate_level;
mod limits;
mod pool;
mod pulses;
mod reading;
mod refusal;
mod upload;
mod waveforms;

pub use circuit::{
    CircuitExperiment, CircuitJobParams, CircuitReadout, Measurement, QasmCircuit,
    get_experiment_name,
};
pub use compile::{CompiledProgram, Compiler, Preprocessed, SetupError};
pub use configuration::{BuildError, get_device_config, get_reading_config};
pub use device::{
    Coupler, Device, DeviceError, Qubit, RELAXATION_DURATION, RESET_DURATION, TIMEGRID,
    get_ahead_qubits, get_default_phase_direction, get_device, get_element_name,
    get_frame_frequencies, to_timegrid,
};
pub use frame::Frame;
pub use limits::{check_pulse_limits, get_calibrated_frame_frequencies};
pub use pool::{CircuitPool, PoolError, STACK_SIZE};
pub use pulses::{PulseOperation, PulseUse};
pub use reading::{GateNeed, MAX_OPERATIONS, NeedKind, ReadCircuit, ReadingContext, read_circuit};
pub use refusal::{CircuitError, Refusal};
pub use upload::{UploadError, check_upload, find_faults};
pub use waveforms::{
    SAMPLE_TIME, format_number, format_samples, get_drag_samples, get_soft_square_samples,
};
