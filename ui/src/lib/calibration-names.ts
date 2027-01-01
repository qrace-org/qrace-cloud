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

/** What the tuner's steps, sweeps and values are called on the pages. */
const NAMES: Record<string, string> = {
  all_xy: "All XY",
  coupler_dc_spectroscopy: "Coupler spectroscopy by current",
  cz_calibration: "CZ calibration",
  cz_chevron: "CZ chevron",
  cz_local_phases: "CZ local phases",
  cz_parametrization: "CZ parametrization",
  cz_rb: "CZ randomized benchmarking",
  motzoi_12_parameter: "1–2 Motzoi parameter",
  motzoi_parameter: "Motzoi parameter",
  n_rabi_12_oscillations: "1–2 repeated Rabi",
  n_rabi_oscillations: "Repeated Rabi",
  punchout: "Punchout",
  qubit_01_spectroscopy: "Qubit spectroscopy",
  qubit_12_spectroscopy: "1–2 spectroscopy",
  qubit_bring_up_spectroscopy: "Bring-up spectroscopy",
  qubit_spectroscopy_vs_current: "Qubit spectroscopy by current",
  rabi_oscillations: "Rabi oscillations",
  rabi_oscillations_12: "1–2 Rabi oscillations",
  ramsey_correction: "Ramsey correction",
  ramsey_correction_12: "1–2 Ramsey correction",
  resonator_spectroscopy: "Resonator spectroscopy",
  resonator_spectroscopy_1: "Resonator spectroscopy, state 1",
  resonator_spectroscopy_2: "Resonator spectroscopy, state 2",
  resonator_spectroscopy_vs_current: "Resonator spectroscopy by current",
  ro_amplitude_three_state_optimization: "Readout amplitude, 3 states",
  ro_amplitude_two_state_optimization: "Readout amplitude, 2 states",
  ro_frequency_three_state_optimization: "Readout frequency, 3 states",
  ro_frequency_two_state_optimization: "Readout frequency, 2 states",
  t1: "T1",
  t2: "T2",
  t2_echo: "T2 echo",
  three_state_discrimination: "Three-state discrimination",
  zz_coupling: "ZZ coupling",

  control_ons: "Control",
  cz_amplitudes: "Pulse amplitude",
  cz_durations: "Pulse duration",
  cz_frequencies: "Pulse frequency",
  gate_modes: "CZ",
  interleaved_cliffords: "Interleaved gate",
  local_phases: "Phase",
  ramsey_delays: "Delay",
  ramsey_frequencies: "Drive frequency",
  ramsey_phases: "Phase",
  mw_amplitudes: "Drive amplitude",
  mw_motzois: "Motzoi parameter",
  number_of_cliffords: "Cliffords",
  qubit_states: "State",
  ro_amplitudes: "Readout amplitude",
  ro_frequencies: "Readout frequency",
  ro_opt_frequencies: "Readout frequency",
  spec_amplitudes: "Drive amplitude",
  spec_frequencies: "Drive frequency",
  X_repetitions: "Pulses",

  A: "Baseline",
  acq_rotation: "Readout rotation",
  acq_threshold: "Readout threshold",
  amp180: "Amplitude of a π pulse",
  alpha: "Baseline slope",
  centroid_I: "Centroid, I",
  centroid_Q: "Centroid, Q",
  cz_dynamic_control: "Phase of the control",
  cz_dynamic_target: "Phase of the target",
  cz_phase: "Conditional phase",
  cz_pulse_duration: "Pulse duration",
  cz_pulse_frequency: "Pulse frequency",
  fr: "Resonance",
  interleaved_p: "Decay per Clifford, interleaved",
  inv_cm_opt: "Confusion correction",
  lda_coef_0: "Discriminant, I",
  lda_coef_1: "Discriminant, Q",
  lda_intercept: "Discriminant, offset",
  minimum: "Deepest point",
  motzoi: "Motzoi parameter",
  omega_01: "Boundary 0–1",
  omega_12: "Boundary 1–2",
  omega_20: "Boundary 2–0",
  p: "Decay per Clifford",
  phi_0: "Phase",
  phi_v: "Phase slope",
  pulse_amp: "Readout amplitude",
  Qe: "External quality factor",
  Ql: "Loaded quality factor",
  tau: "Time constant",
  theta: "Asymmetry",
  time: "Decay time",
};

/** Writes the name of a step, a sweep or a value of a calibration for people. */
export function formatCalibrationName(name: string): string {
  const known = NAMES[name];
  if (known) return known;
  const words = name.replace(/_/g, " ").replace(/^cz /, "CZ ");
  return words.charAt(0).toUpperCase() + words.slice(1);
}
