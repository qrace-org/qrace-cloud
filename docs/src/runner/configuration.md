# Configuration

An instance of the runner is a folder with its settings and its files. `qrace-runner provision` makes both, with values to start
from, as [Deployment](deployment.md#install-as-a-service) says. Change them for your chip, and restart the runner. A service keeps what
a recalibration writes apart, in `/var/lib/qrace-runner/<name>`.

## The files

`runner.env` has every setting, with what it does and its recommended value. It is also in the repository, as
[`env.example`](../../../runner/examples/env.example). These settings name the other files:

| File | Setting | What is in it |
| --- | --- | --- |
| `runner_config.toml` | `QRACE_RUNNER_CONFIG` | The chip: its name, its qubits and couplers, its limits and its recipes |
| `instruments.yml` | `QRACE_RUNNER_INSTRUMENTS_FILE` | The addresses of the instruments, and the modules in them |
| `hardware-config.json` | `QRACE_RUNNER_HARDWARE_CONFIG_FILE` | How the instruments are wired to the chip |
| `calibration.seed.toml` | `QRACE_RUNNER_CALIBRATION_SEED` | The calibration to start from. Each recalibration writes it again |
| `device_config.calib.toml` | `QRACE_RUNNER_CALIBRATION_DEVICE_CONFIG_FILE` | The rough values from which a first recalibration starts |
| `node_config.calib.toml` | `QRACE_RUNNER_CALIBRATION_NODE_CONFIG_FILE` | What each step of a recalibration sweeps, where it is not the default |
| `spi_config.calib.toml` | `QRACE_RUNNER_CALIBRATION_SPI_CONFIG_FILE` | Which output of an SPI rack biases which coupler |

The [examples](../../../runner/examples) have a comment on what is not obvious. A setting can also be given in the
environment, which [overrides the file](deployment.md#serve-several-devices-from-one-process).

### The instruments

The runner plays on [Qblox](https://docs.qblox.com) clusters, and sets the currents of couplers with a Qblox SPI rack.

- **`instruments.yml`** lists the clusters with their addresses and modules, and the rack with its port. `is_dummy: true` marks one that
  is not there: a dummy cluster needs a [simulated chip](#simulated-devices), and the runner does not start without it.
- **`hardware-config.json`** is a hardware compilation config of Qblox: which output drives which qubit, and at which frequencies its
  local oscillators are. The toolkit
  [describes what it reads of it](https://qrace-org.github.io/qrace/latest/control/reference/qblox-compiler.html).

`qrace-runner check-gate-level runner.env` checks the hardware config with the config and the calibration of the chip, without
touching an instrument.

### The chip

`runner_config.toml` describes the chip:

- **`[general_config]`** has its name and its size. Keep the `name` that `provision` has set, as a cloud knows the chip by it.
  `max_clbits` is the most classical bits that a circuit may have, 1024 if it is left out. A circuit with more is refused.
- **`[device_config]`** has its qubits, its couplers and which values of each are published.
- **`[recalibration.recipes]`**, **`[pulse_limits]`** and **`[simulator.chip]`** are optional, and described below.

## Calibrators

`QRACE_RUNNER_CALIBRATOR` says what recalibrates the chip:

| Value | Recalibrates with |
| --- | --- |
| `qrace-tuner`, the default | [The toolkit's tuner](https://qrace-org.github.io/qrace/latest/tuner/design.html), which is built into the runner |
| `none` | Nothing: the chip keeps the calibration of its seed |

The tuner needs the device config and the node config above: if one is missing, the runner does not start, and names it. The SPI
config is for couplers only.

The chip is recalibrated every `QRACE_RUNNER_DEFAULT_RECALIBRATION_INTERVAL` seconds, a day by default, and also when the runner
starts if `QRACE_RUNNER_SHOULD_RECALIBRATE_AT_START` is `true`.

- **The first recalibration** starts from the rough values of the device config. Those after it start from the results of the last, which
  are kept beside the seed in `<seed>.qrace-tuner.json`.
- **The node config** names only [nodes of the tuner](https://qrace-org.github.io/qrace/latest/tuner/reference/session.html), and any other
  is refused. It does not set their order. The benchmarking runs last, so that a qubit that fails it still has its couplers
  calibrated.
- **Couplers** are recalibrated if there is an SPI rack, and the SPI config for it. Without them they keep their calibration. If
  the pulse of a coupler goes through a mixer, the device config has the frequency of that, as `cz_mixer_frequency = 4.4e9`.

### Recalibration recipes

A recipe is a part of a recalibration: a list of the tuner's nodes, with a name. An administrator of the cloud runs it from the page of the
chip, and a scheduled one also runs by itself. Recipes are in `runner_config.toml`:

```toml
[recalibration.recipes.benchmark_only]
label = "Randomized benchmarking only"
nodes = ["randomized_benchmarking"]
trigger = "manual"

[recalibration.recipes.readout_hourly]
label = "Readout, hourly"
nodes = ["resonator_spectroscopy", "ro_frequency_two_state_optimization", "ro_amplitude_two_state_optimization"]
trigger = "scheduled"
interval = 3600
```

| Key | What it is |
| --- | --- |
| the table's name | the recipe's name, lowercase letters, digits and `_`, as it goes into URLs |
| `label` | what the pages show |
| `nodes` | qrace-tuner's node names, run in this order, each at most once |
| `trigger` | `manual`, run by hand only, or `scheduled`, also run every `interval` seconds |
| `interval` | whole seconds above 0: required when scheduled, refused when manual |

- **It needs a full recalibration first**, and fails without one. It starts from the results of the last recalibration, and what it finds is
  saved and used as that of a full one is.
- **Nodes of qubits** run on all qubits, and **nodes of couplers** on the couplers that a full recalibration would calibrate. If there are
  none, those nodes are skipped.
- **A mistake in a recipe**, such as a node that the tuner does not have, stops the runner from starting, and it names the recipe and the
  key. So does any recipe with `QRACE_RUNNER_CALIBRATOR=none`.

The schedules follow the file at every start, as [the dispatcher](./dispatcher.md#recalibration) describes.

## Phase directions

An `rz` plays nothing: it shifts the phase of the pulses after it, and so do the phase corrections of a CZ. Whether a positive shift moves
the carrier of a qubit's drive ahead or behind depends on its wiring and its local oscillator (LO). Say which for each qubit in
`runner_config.toml`:

```toml
[device_config.phase_directions]
q12 = "behind"
q14 = "ahead"
```

A qubit left out is `"ahead"` if its drive's LO, in the hardware config, sits below its
frequency, and `"behind"` if not. Jobs, the published `defcal`s and the calibrator follow the setting, so recalibrate the
couplers after a change.

To find it for a qubit whose `x` is calibrated, run `sx; rz(pi/2); ry(pi/2);`. That gives 1 if the direction is right, and 0 if it is
wrong. With a wrong one, the CZs of the qubit do not entangle after a recalibration either.

## Pulse-level limits

A device runs pulse-level jobs, OpenQASM 3 with OpenPulse `cal` blocks and `defcal`s, only
from the projects the cloud lets send them, and only within the limits its operators set in the
`[pulse_limits]` section of its `runner_config.toml`. A device without the section refuses
every pulse-level job; gate-level jobs run either way.

Each job is checked at upload, refused with the reason if it is beyond a limit, and checked
again before it runs. The limits:

| Key | Unit | What it bounds |
| --- | --- | --- |
| `max_amplitude` | fraction of full scale, by kind | the largest \|sample\| of a waveform |
| `max_frequency_offset` | Hz | how far `set_frequency`/`shift_frequency` move a frame from its calibrated frequency |
| `max_energy_per_shot` | full scale² · s, by kind | the sum of \|sample\|² · dt on one frame in one shot |
| `max_energy_per_job` | full scale² · s, by kind | the same over the job: per-shot energy × shots, summed over circuits |
| `max_pulse_duration` | s | a circuit's pulse-level blocks in one shot |
| `max_samples_per_waveform` | samples | one waveform, as played |
| `max_capture_duration` | s | one capture |

The limits by kind take a kind of frame each: `drive`, `readout` or `coupler`. A kind left
out of any of them may not be played at all, so leaving out `coupler` keeps jobs off the
couplers, as on a chip whose couplers are parked by hand.

For a sense of the energies: a constant pulse of 0.3 for 100 ns is 0.3² × 100e-9 = 9e-9; at
1000 shots in each of two circuits, the job puts 1.8e-5 on that frame.

The device publishes the limits to the cloud as its `pulse_limits`, so that users can read them
before they write a job.

[`runner_config.example.toml`](../../../runner/examples/runner_config.example.toml) has such a section, commented out. Its values are
placeholders: choose yours for the chip, its fridge and its amplifiers. `qrace-runner check-gate-level` warns of a device without limits.

## Simulated devices

`qrace-runner provision` makes an instance with a simulated chip, of one qubit or of two and their coupler:

```shell
qrace-runner provision sim_2q --device sim_2q --folder .
```

It takes pulse-level jobs, within [limits](#pulse-level-limits) as wide as its instruments play. The cloud still says which projects
may send them.

A section `[simulator.chip]` in `runner_config.toml` makes a device a simulated one. It has the true values of the chip, which the
calibration does not see, so the calibration can be a little off, as that of a real chip is. The runner compiles jobs for the dummy
cluster as it does for a real one, and [the toolkit's twin](https://qrace-org.github.io/qrace/latest/control/reference/twin.html)
plays the result on the chip.

```toml
[simulator.chip]
# the standard deviation of a shot's I, and of its Q, averaged over a microsecond, in
# full-scale units of the readout module's input
readout_noise = 0.0067
# whether coupled transmons pick up their static ZZ while idle
should_simulate_static_zz = true
# repeats its shots' levels and noise on every start; fresh each time if left out
noise_seed = 1
# the bins a turn of a CZ's carrier phase is rounded to; 0 plays it exactly
flux_phase_bins = 64

[simulator.chip.qubits.q12]
frequency = 4.5116e9        # Hz, of |0> to |1>
anharmonicity = -0.21e9     # Hz, of |1> to |2> less that of |0> to |1>
rabi_frequency = 1.62e8     # Hz, of a resonant drive of amplitude 1
t1 = 6e-5                   # s
t2 = 5e-5                   # s, at most twice t1

[simulator.chip.resonators.q12]
frequency = 7.2601e9        # Hz, its dip with the transmon in |0>, at a weak readout
dispersive_shift = -0.5e6   # Hz, of its dip with the transmon in |1>
bare_frequency = 7.2581e9   # Hz, its dip at a readout too strong for the transmon to move it
critical_amplitude = 0.4    # the readout amplitude that moves the dip half way there
internal_quality = 60000
coupling_quality = 20000

[simulator.chip.couplers.q12_q13]
max_frequency = 7.5e9       # Hz, at zero flux
anharmonicity = -0.15e9     # Hz
flux_offset = 0.25          # flux quanta it sits at, without a DC current
flux_per_current = 100.0    # flux quanta of an ampere of DC current
flux_per_amplitude = 0.1    # flux quanta of a flux pulse of amplitude 1
asymmetry = 0.0             # optional; of its junctions, its Josephson energy left at half a quantum

[simulator.chip.couplers.q12_q13.couplings]
q12 = 0.1e9                 # Hz
q13 = 0.1e9
```

`instruments.yml` then lists one cluster, and dummies only. The hardware config wires the port `:mw` and `:res` of each qubit and `:fl` of
each coupler to the chip, and the frequencies of the qubits must be within reach of their local oscillators.

### Digital twins

A simulated device can be the digital twin of a real one, to try on it what is to run there:

```toml
[general_config]
name = "loke-twin"
twin_of = "loke"            # the name of the real device
simulator = true
```

The pages and the results files then say that it is one, and the cloud keeps that with each of its jobs. It is a device of its own, with its
own queue, bookings and calibration, so it takes no time on the real one.

`--twin-of` makes one from the configs and the calibration of the real device:

```shell
qrace-runner provision loke-twin --twin-of loke/runner.env --folder . --port 8001
```

Its chip has the frequencies, pulses and coherence times of that calibration. What no calibration measures, such as the noise of the readout,
is an example, and its comment in `runner_config.toml` says so. Set those values, then calibrate the twin.

### What is simulated

- **Qubits** are transmons of three levels, with a frequency, an anharmonicity, a Rabi frequency, a T1 and a T2, and a `phase_direction` if
  it is given. They keep their state from shot to shot, so a reset is a wait in which they relax.
- **Readout.** Each qubit has a resonator, a dip at `frequency` while the qubit is in |0>. It moves by `dispersive_shift` in |1> and by twice
  that in |2>, and towards `bare_frequency` as the readout gets stronger: half way at `critical_amplitude`. Each shot draws a level from
  the state of the qubit and adds `readout_noise`. A measurement dephases the qubit, and does not collapse it.
- **Couplers** are flux-tunable transmons with a `max_frequency` and an `anharmonicity`, coupled to both their qubits. Without a current they
  sit at `flux_offset` flux quanta. The `asymmetry` of their junctions is optional, and so are `t1` and `t2`, which go together.
- **A CZ** is a flux pulse at the difference of the frequencies of |11> and |02>, or |20>. It reaches the coupler through a mixer at 4.4 GHz,
  which halves it, and moves it by `flux_per_amplitude` flux quanta at amplitude 1. A full swap gives |11> a phase of about π. Park the
  coupler off its sweet spot, or the pulse does not move it at its own frequency.
- **Static ZZ.** Coupled qubits also shift each other while idle, unless `should_simulate_static_zz = false`.
- **Currents.** If `instruments.yml` lists an SPI rack, its currents move a coupler by `flux_per_current` flux quanta an ampere. Without one,
  each coupler stays at its `flux_offset`.
- **Chance.** Levels and noise are different each time the runner starts. With a `noise_seed` they repeat.
- **Speed.** The phase of a CZ's pulse is rounded to one of `flux_phase_bins` in a turn, 64 by default, so that shots share their work. That
  puts a population off by about 0.001. `flux_phase_bins = 0` is exact, and takes some 100 ms for a shot of 20 CZs.

A simulated device recalibrates as a real one does, in one to three minutes. The rough values in its device config must be close enough
for the sweeps of the node config to find the true ones.
