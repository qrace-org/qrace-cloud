# Executors

The executor compiles a job's circuits into the device's native programs and runs them. This
page is for contributors who change how circuits compile or run. What the runner does to a
circuit that can change a job's *results* is in [how_circuits_run.md](how_circuits_run.md).

The runner has one executor, `QraceControlExecutor` (`src/libs/executor`, with the device
and compilation side in `src/libs/circuits`). It
compiles each circuit as an OpenQASM 3 program with qrace-control and runs it with qrace-control's own
driver on Qblox clusters, or on qrace-control's twin of a simulated chip (see
[below](#simulated-devices)). It recalibrates with qrace-tuner.

## What an executor does

The executor holds the state a device's jobs run with: its instruments, real clusters or the
twin of a simulated chip. A heavy worker drives it through the `Executor` trait
(`src/libs/executor/shared.rs`):

| Method | Does |
| --- | --- |
| `preprocess` | compiles a job's circuits into experiments and estimates their duration |
| `run` | runs the experiments and writes the IQ points |
| `recalibrate` | recalibrates the device, with a recipe's nodes or all of them, until asked to stop; returns the calibration it found, or `None` |
| `keep_calibration` | keeps that calibration, which `recalibrate` does not, so a cancelled one leaves no trace |
| `close` | releases the instruments |

A job goes through it in three steps:

1. **Preprocessing** compiles the job and estimates its duration, which the booking rules need.
2. **Execution** runs it and writes the IQ points.
3. **Postprocessing**, in a light worker, discriminates the IQ points into each shot's
   classical register.

Only a heavy worker builds the executor. The API reads the circuits of jobs as they are
uploaded with `src/libs/circuits`, which starts no instrument or twin.

## Gate-level jobs

A job file's `params` (`CircuitJobParams`, in `src/libs/circuits/circuit.rs`) hold OpenQASM 3
circuits, with `shots`, `meas_level` and `meas_return`. Each circuit has a `name`, its
`qasm` and, optionally, `num_clbits`: if given, it must match the classical bits the OpenQASM
declares; if not, the circuit has those. A circuit that includes files has them in `includes`, each text by the name in its
`include`, as `{"gates.qasm": "gate flip a { x a; }"}`. What is wrong in one of them is told with its name and the place
there, at the `line` of the `include`.

`meas_level` says how far the measurements are worked out:

| `meas_level` | Result | `meas_return` |
|---|---|---|
| 2, the default | the bits of each shot | always `single` |
| 1 | an IQ point for each measured bit | `single`, for each shot, or `avg`, for their mean |
| 0 | the signal of each measured bit, a value each nanosecond | always `avg` |

At level 0 the signal is not mixed down. The results file gives the `frequency` it is still at, and the time from where the
phase of that frequency is zero to the first value, as `start`: integrated with them, it gives the IQ point of level 1. A
readout module records one trace at a time, of at most 16,384 ns, so a circuit runs once for each of its measurements, and
its duration is that many times as long. A job records at most 256 traces.

Each circuit goes to qrace-control as it was written, with a device configuration built from the
device's calibration (`configuration.rs`). Circuit qubit `i` is the device's `i`-th
qubit, by the number in its id. See [how_circuits_run.md](how_circuits_run.md) for the timing
rules, and [below](#compiling-and-running) for compilation.

**What a circuit may hold** is what qrace-control converts for this device:

- the gates of OpenQASM's `stdgates.inc` (and `qelib1.inc`), the circuit's own gate
  definitions, and the modifiers `ctrl @`, `negctrl @`, `inv @` and `pow @`;
- `measure`, `reset`, `delay` and `barrier`;
- `for`, `while`, `if` and `switch` on values known before the circuit runs, subroutines,
  `let` aliases, constants and classical variables. A loop is written out, and a circuit may
  write out at most 100,000 operations (`MAX_OPERATIONS` in `reading.rs`).

**Refused**, among others: an `if` on a measured bit (the device integrates every measurement
and does not threshold it), an `input`, a `defcal` of `measure` or `reset`, a measurement
whose result is kept in no bit declared at the top level (so a subroutine that measures
returns the measurement itself, `return measure q;`, not a bit of its own), and an
assignment to a bit of other than a measurement, a capture or a subroutine's result, which
would not reach the results.

**Refused at upload.** The upload reads each circuit (`read_circuit` in
`reading.rs`): it counts what the program declares, converts it on a device
configuration with a stand-in for every calibrated pulse, and so refuses with 422 a circuit
the device cannot run before the job is created: one that is not valid OpenQASM 3, a gate
given the wrong parameters or qubits, anything refused above, a `num_clbits` other than the
OpenQASM's, more qubits than the device has, more classical bits than its `max_clbits` (1024
unless its runner config sets it), or a CZ on qubits no coupler couples. The qubits and
classical bits are counted from the registers' declared sizes before the program is
converted, so a huge one, as `qubit[100000000] q;`, is refused at once. The `detail` gives the
reason, the circuit's index in the job file and the line (from 1) and column (from 0) of what is
wrong. These two are `null` where no one place is at fault or qrace-control does not say it, as for a measurement
that keeps no result:

```json
{
  "detail": {
    "message": "circuit bell is not valid OpenQASM 3: line 4, column 0: expected ';' after a gate, found 'cx'",
    "circuit_index": 0,
    "line": 4,
    "column": 0
  }
}
```

`POST /jobs/check` checks circuits the same way and makes no job. It takes the `params` of a job file, and
the cloud says whether they may be pulse-level; for a registered client its entry says that:

```json
{"params": {"circuits": [{"name": "bell", "qasm": "…"}], "shots": 1024}, "is_pulse_allowed": false}
```

The answer is 200 with `{"faults": [...]}`, empty if an upload of the circuits would be taken. Each fault has the fields of
the `detail` above. There is at most one for each circuit; if every circuit is fine and the job is not, as for its
pulses, there is one whose `circuit_index` is `null`.

Checks are done one after the other on a thread of their own, so uploads do not wait for them. Up to 8 are made or wait; the
answer to another one, or to one that waits too long, is 429. A check ends after 1,000,000 operations, loops written out, or
10 seconds: with the faults found until then, or with 400 if there are none, as its circuits are too large to check
together. A faulty circuit counts as 100,000 operations, so at most ten are told of. A check that nobody waits for is given
up.

What depends on the calibration, as a gate on an uncalibrated qubit or a CZ whose coupler is
not calibrated, is checked in preprocessing only: a job may wait in the queue, as behind a
booking, while the device is recalibrated, so the calibration at upload need not be the one
it runs on. Preprocessing reads each circuit again too. What fails there, or a circuit that
measures no qubit, fails the job with the reason as its `failure_reason`.

**Readout.** Each measurement is acquired on its own channel, numbered in the order the
circuit measures. The `CircuitReadout` saved with the results maps each channel to its qubit
and classical bit. Postprocessing puts each measurement in its bit (bit 0 least
significant); a later measurement of a bit replaces an earlier one.

A job file with a `qobj`, the format of older programs, is refused at upload with 400.

## Pulse-level jobs

A circuit may hold OpenPulse, which qrace-control converts:

- a `cal` block, or
- a `defcal` that replaces the gate it matches by name, physical qubits and parameters.

These play on the frames the device publishes, named after its ports (`q12_drive`,
`q12_readout`, `q12_q13_coupler`). They support waveform generators or sample arrays, phase
and frequency and scale shifts and sets, delays, barriers, and `capture_v1` into a classical
bit (read out as a measurement of the frame's qubit). `capture_v2` and `capture_v3` are
refused, as are frames of the circuit's own (`newframe`). A frame moved below 0 Hz is
beyond the pulse limit on how far a frame's frequency may move.

A frame the device publishes but its calibration leaves out may not be used, not even by a
`delay` or a `barrier`: the job is refused with the pulse limits, at upload. qrace-control plays one
sample of a waveform a nanosecond, so a device whose `dt` is not 1 ns fails a job that plays one,
in preprocessing.

**Who may send one.** Pulse-level jobs are allowed only when both hold:

- The cloud says the user's project may send them. It says so when it asks for the job token,
  which carries a `pulse` claim (`Claims::is_pulse_allowed` of `src/services/access`).
- The device's runner config sets `pulse_limits` (`limits.rs`): amplitude and
  energy per kind of frame, how far a frame's frequency may move, samples per waveform, and
  the duration of a capture and of a shot's pulse-level blocks. A device without them takes
  no pulse-level jobs. See [configuration.md](configuration.md#pulse-level-limits).

Both are checked at upload. The limits are checked again before the job runs. They are
checked on what qrace-control converts and times of the circuit, loops written out, so a `defcal`
used in a loop counts each time.

**Published `defcal`s.** A device that takes pulse-level jobs publishes its frames, and its
`x`, `sx`, `rz` and `cz` as `defcal`s, with its calibration (`defcals.rs`). Each is the gate's pulses written out as samples, delays and phase
shifts, so a job that copies one plays exactly what the gate plays. `measure` is not published, as jobs may
not define it.

**Phase directions.** A phase shift moves a drive's carrier ahead or behind, as the device
config's [`phase_directions`](configuration.md#phase-directions) says. Where it is ahead, the executor negates the shifts of `Rz` and of a `cal` block, and the
published `defcal`s carry the negated shifts. A CZ's phase corrections are not negated: the
calibration keeps them as the shifts to play, which the calibrator, told the directions, finds.

## Checking a device's configs

`qrace-runner check-gate-level` checks a device's configs for gate-level jobs without touching its
instruments. It reports missing calibration and LDA values, couplers whose CZ plays no pulse,
and hardware config that qrace-control refuses or that would put an NCO beyond ±500 MHz.

## Compiling and running

The executor reads the runner config, the hardware config (`hardware-config.json`, a Qblox
hardware compilation config) and the instruments file (`instruments.yml`), for the clusters'
addresses and modules.

**Compiling.** The executor builds qrace-control's device configuration from the calibration
(`configuration.rs`), again after each recalibration: each transmon's and coupler's
pulses (`device.rs`), with `rxy` the samples of a DRAG pulse
(`waveforms.rs`), which the published `x` and `sx` give, `rz` a phase shift,
negated where the carrier goes ahead, `cz` the coupler's soft square pulse and its phase
corrections, and `measure` the readout pulse and its integration; the frames the device
publishes; and the `program_rules` that time a program as
[how circuits run](how_circuits_run.md) says, as late as possible. qrace-control converts the
circuit, times it on that configuration and compiles it for the clusters. A job's duration is
its compiled shot's, times the shots.

**Running.** qrace-control's driver uploads each cluster's program, starts them, waits for them
and reads the acquisitions, which are saved as a variable per channel, its points by
repetition, or their mean.

A readout module with no input wired reads through its first input.

## The results file

Each job leaves one file with every point it measured, which its user downloads with `GET /logfiles/{job_id}`. It is a
[dataset](https://qrace-org.github.io/qrace/latest/control/reference/datasets.html) in the `.npz` format, so numpy opens it:

```python
import numpy as np

results = np.load("job.npz")
points = results["circuit0_measurement1"]  # the second measurement of the job's first circuit
```

| Variable or axis | Holds |
|---|---|
| `circuit0_measurement1` | a complex IQ point for each shot, or their mean with a `meas_return` of `avg` |
| `shot` | the numbers of the shots |
| `time_1000ns` | the times in seconds of a trace of that length, at a `meas_level` of 0 |

A variable's attributes name its `circuit`, `qubit` and `clbit`, and the `frequency` in Hz and the `start` in seconds of a trace. The file's own are the job's `job_id`, `tuid`,
`meas_level`, `meas_return` and `shots`, and its `circuits`, each with its measurements as pairs of a qubit and a bit. `device` is the
name of the chip, and `twin_of` that of the real one if the job ran on its [digital twin](configuration.md#digital-twins).

### Encrypted jobs

For a job of an [encrypted project](cloud.md#jobs-of-encrypted-projects), the executor gets the key of the job. It encrypts with it the
preprocessed experiments, each line of the experiment's `log.txt`, and the results file, which is made in memory and written
encrypted from its first byte. A file is in pieces of 64 KiB, each encrypted by itself with its number (`src/libs/crypto/sealed_file.rs`).

## Simulated devices

A runner config's `[simulator.chip]` section puts a simulated chip behind the device's dummy
cluster. The chip has true parameters that the device's calibration does not see, so the
calibration may be off, as on a real chip. How to configure one is in
[configuration.md](configuration.md#simulated-devices). A device with a dummy cluster and no
chip, or a chip behind an instrument that is not a dummy, refuses to start.

**How it plugs in.** The executor starts qrace-control's twin with that chip (`src/libs/executor/twin.rs`),
wired as the hardware config connects the instruments file's cluster, and runs on the twin's
cluster with the driver that runs real ones. The twin plays one cluster: qrace-control's twin can
play several, wired by a `synq` cable, but the executor does not start them in step. The chip
and the wiring are qrace-control's own typed objects, built from the parsed chip config, and the
hardware config is read into qrace-control's once, when the executor starts. A CZ's carrier phase
is rounded to the chip's `flux_phase_bins`, so that a shot of 20 CZs takes some 15 ms.

**What it models**, as qrace-control's documentation of its twin details: three-level transmons
with T1 and T2, each resonator's response to the readout tone with noise, flux-tunable
couplers, whose DC current from the SPI rack moves them and whose flux pulses give the CZ. A
transmon keeps its state from shot to shot: a reset is a wait, so too short a one leaves it
excited.

**Phase directions.** Each qubit of the chip has its own true `phase_direction`, by default
that of its LO, as for a device's.

## Recalibration

With `QRACE_RUNNER_CALIBRATOR=qrace-tuner`, the executor recalibrates with qrace-tuner on its
clusters' addresses, or its twin's, from the calibration configs (see
[Calibrators](configuration.md#calibrators)), and keeps the calibration in the seed file and
for the jobs after it. The twin emulates the SPI rack the instruments file lists, its DACs
those of the SPI config, so that the tuner sets the couplers' currents on the chip as on a
real rack; on real clusters, it sets them on the file's rack unless it is a dummy. The twin's
rack starts at 0 A, so the executor sets each coupler it biases to its calibration's parking
current when it starts, as a real rack keeps it from the recalibration before.

## Adding an executor

1. **Create the type.** Add a folder beside `src/libs/executor` with a type that implements the `Executor`
   trait above. If the runner needs a tune-up, such as training a discriminator,
   do it in the constructor and put the result in its runner config; the heavy worker
   publishes that config to the cloud once the executor is loaded.
2. **Compile circuits.** `read_circuit` of `src/libs/circuits` gives you where a circuit's acquisitions
   go, a channel each, and what its pulse-level blocks do. Compile the circuit's OpenQASM,
   with the device's calibration, into what your runner runs, and keep that readout with it.
   Refuse anything you cannot play.
3. **Load it** where the heavy worker builds its executor
   (`src/services/devices/resources.rs`), by a new setting in
   `src/libs/config/settings.rs` or a section of the runner config.
4. **Wire it up.** Add its settings to `examples/env.example` and example configs beside
   `hardware-config.example.json`, and have `pkg/provision.sh` write them for a new instance.
   Document it here.
5. **Test it.** Run the whole suite.
