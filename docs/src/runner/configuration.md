# Configuration

How to configure a runner. The commands are run in the folder `runner` of a checkout; for an installed runner,
`qrace-runner provision` writes the same files.

## General Configuration

To configure the entire application, we use `.env` files.   

Just copy the [`examples/env.example`](../../../runner/examples/env.example) to `.env` and update the variables there in.

```shell
cp examples/env.example .env
```

Without `QRACE_RUNNER_ENV_FILE`, `qrace-runner` reads the `.env` of the folder it is started in. A file a setting
does not name is looked for by its default name in the folder holding the `qrace-runner` binary, or, for a
binary that cargo built, in the checkout.

## QBLOX Instruments Configuration

We use two templates for how to configure this application to control the
[QBLOX instruments](https://qblox-qblox-instruments.readthedocs-hosted.com/en/main/index.html) that control the quantum computer:
[`hardware-config.example.json`](../../../runner/examples/hardware-config.example.json), a Qblox hardware compilation config, which qrace-control reads,
and [`instruments.example.yml`](../../../runner/examples/instruments.example.yml), the clusters' addresses and modules.

Its `config_type` is `"QbloxHardwareCompilationConfig"`; quantify-scheduler's
`"quantify_scheduler.backends.qblox_backend.QbloxHardwareCompilationConfig"` still loads, with a
deprecation warning.

Just copy them to `hardware-config.json` and `instruments.yml`, in the root folder of the project, and update their variables and you are good to go.

```shell
cp examples/hardware-config.example.json hardware-config.json
cp examples/instruments.example.yml instruments.yml
```

### Dummy QBLOX Instrumments

You may wish to run some dummy QBLOX instruments if you don't have access to the physical QBLOX instruments

We already have a preconfigured [`dummy-hardware-config.json`](../../../runner/tests/fixtures/dummy-hardware-config.json) and
[`dummy-instruments.yml`](../../../runner/tests/fixtures/dummy-instruments.yml) for this in the `tests/fixtures` folder.

Copy them to the root folder of the project.

```shell
cp tests/fixtures/dummy-hardware-config.json hardware-config.json
cp tests/fixtures/dummy-instruments.yml instruments.yml
```

_NOTE: You can find out more about the configuration properties in the hardware config by 
visiting the [Qblox docs](https://docs.qblox.com)._  

_NOTE: You could choose to use different names for these files e.g. `foobar.json`.
You however need to explicitly set these names in the `.env` file, e.g. `QRACE_RUNNER_HARDWARE_CONFIG_FILE=foobar.json`
and `QRACE_RUNNER_INSTRUMENTS_FILE=foobar.yml`_  

### General Runner Configuration

We configure all runners using the `runner_config.toml`.   
We use the [`runner_config.example.toml`](../../../runner/examples/runner_config.example.toml) as a template.  

A `[simulator]` section in it makes the device a simulated one, a chip behind dummy clusters; see
[Simulated Devices](#simulated-devices).

`max_clbits` in `[general_config]` is the most classical bits a circuit may have, what the
device's readout instruments can acquire per shot; it is 1024 if left out. A circuit that
declares more is refused at upload with 422.

_NOTE: You don't need to pass the `.env` file, the `runner_config.toml` file or the instrument files to the 
start script as these are automatically loaded for you._  

### Calibrators

A device recalibrates with the calibrator `QRACE_RUNNER_CALIBRATOR` names:

| `QRACE_RUNNER_CALIBRATOR` | Recalibrates with |
| --- | --- |
| `qrace-tuner` (default) | qrace-tuner, from `QRACE_RUNNER_CALIBRATION_DEVICE_CONFIG_FILE`, `QRACE_RUNNER_CALIBRATION_SPI_CONFIG_FILE` and `QRACE_RUNNER_CALIBRATION_NODE_CONFIG_FILE` |
| `none` | nothing: the device keeps its seed's calibration |

The runner installs qrace-tuner. A device whose calibration configs are missing refuses to
start, naming the file; set `QRACE_RUNNER_CALIBRATOR=none` for one that is never recalibrated.

qrace-tuner reads device and SPI configs in tergite-tuner's formats. Its node config names
only qrace-tuner's nodes, as it refuses any other, and gives each sweep's range:
`tests/fixtures/chip_node_config.toml` is the simulated chip's. It runs the nodes of a
recalibration from the device config's guesses the first time and from the last
recalibration's results after, which it keeps beside the seed as
`<seed>.qrace-tuner.json`. A coupler whose CZ plays through a mixer has its frequency in
the device config, `cz_mixer_frequency = 4.4e9`. The benchmarking runs last, so that a qubit
whose fit fails it still has its couplers calibrated. It recalibrates the couplers where an SPI
rack sets their currents: a simulated chip's twin emulates the rack the instruments file lists,
its DACs those of the SPI config. Without one, the couplers keep their calibration. A
calibrator is `QraceTunerCalibrator`, in `crates/libs/calibrator`.

qrace-control and qrace-tuner are built into the `qrace-runner` binary. Building it builds them
too, from the folders beside this one ([deployment.md](deployment.md#build-from-source)).

#### Recalibration Recipes

A recipe is a named, ordered list of calibrator nodes in the device's `runner_config.toml`,
which MSS's admins run from the dashboard, in place of the full recalibration's every node. A
scheduled recipe also runs on its own.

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
| `label` | what the dashboard shows |
| `nodes` | qrace-tuner's node names, run in this order, each at most once |
| `trigger` | `manual`, run by hand only, or `scheduled`, also run every `interval` seconds |
| `interval` | whole seconds above 0: required when scheduled, refused when manual |

Qubit nodes run on all the device's qubits, and coupler nodes on the couplers a full
recalibration would tune; on a device with none to tune they are skipped with a warning. A
recipe starts from the results of the last recalibration, as a full one does, and its
calibration is saved, applied and sent to MSS as a full one's. The couplers' calibration is
kept where the recipe runs none of their nodes.

A recipe needs a full recalibration first: until one has saved its results, there is nothing
to start from but the guesses of the calibrator's device config, which the recipe would save
for all it does not measure. A recipe's run before then fails, saying so.

A wrong recipe, one naming a node the calibrator does not have, or any recipe with
`QRACE_RUNNER_CALIBRATOR=none` stops the start, naming the recipe and the field. The schedules follow
the config at every start: see [the dispatcher](./dispatcher.md#recalibration).

#### Phase Directions

A virtual Z and a CZ's phase corrections shift the phase of a qubit's drive. Whether a positive
shift moves the carrier ahead or behind differs between qubits and setups, and may change with
the wiring or the LOs. Say which for each qubit in `runner_config.toml`:

```toml
[device_config.phase_directions]
q12 = "behind"
q14 = "ahead"
```

A qubit left out is `"ahead"` if its drive's LO, in the hardware config, sits below its
frequency, and `"behind"` if not, as was found on hardware. Jobs, the published `defcal`s and
either calibrator follow the setting, so recalibrate the couplers after changing it.

If a qubit's is wrong, its CZs do not entangle after a recalibration, and `sx; rz(pi/2);
ry(pi/2);` leaves it in |0> instead of |1>. That circuit is a quick way to find it on a qubit
whose `x` is calibrated.

`reverse_phase_qubits`, which it replaces, still loads with a deprecation warning: its qubits
are `"ahead"`.

#### Pulse-level Limits

A device runs pulse-level jobs, OpenQASM 3 with OpenPulse `cal` blocks and `defcal`s, only
from the projects MSS lets send them, and only within the limits its operators set in the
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

The device publishes the limits to MSS as its `pulse_limits`, so that users can read them
before they write a job.

The commented section in [`runner_config.example.toml`](../../../runner/examples/runner_config.example.toml)
shows the shape; its values are placeholders, to be replaced with limits chosen for the chip,
its fridge and its amplifiers. `qrace-runner check-gate-level <device>.env` warns of a
device that sets none.

#### Simulated Devices

A `[simulator.chip]` section in its `runner_config.toml` puts a simulated chip behind the
device's dummy cluster: its jobs compile for the cluster, as on hardware, and qrace-control's
twin of the cluster plays the compiled programs on the chip's true parameters, which its
calibration does not see, so the calibration may be off as a real chip's is. Its instruments
file lists dummy instruments only, and one cluster; the hardware config's connectivity
wires each qubit's `:mw`, `:res` and each coupler's `:fl` port to the chip, and the qubits'
frequencies must lie within reach of their LOs. The `readout_iq` of the QuTiP simulators it
replaced, and a resonator's `amplitude` and `phase` of the simulator before tergite-twin, are
refused. A device with a dummy cluster must have the section: without it, it refuses to start.

- Each drive line's output plays on a transmon of three levels with the chip's frequency,
  anharmonicity, Rabi frequency, T1 and T2, and its `phase_direction`, if given. A transmon
  keeps its state from shot to shot, so a reset is a wait it relaxes in.
- A measurement integrates the readout tone after its feedline: a hanger resonator per
  transmon on it, each a dip at `frequency` with its transmon in |0>, moved by
  `dispersive_shift` in |1> and twice that in |2>, and towards `bare_frequency` as the readout
  amplitude nears `critical_amplitude`. Each shot reads a level drawn from the transmon's
  populations, with `readout_noise` about it.
- A coupler is a flux-tunable transmon of `max_frequency` and `anharmonicity`, coupled to
  each of its qubits, sitting at `flux_offset` flux quanta; `asymmetry`, of its SQUID's
  junctions, and `t1` and `t2`, together, are optional. Its flux pulse, on its `:fl` port,
  reaches it through a mixer at 4.4 GHz, which halves it: `flux_per_amplitude` flux quanta at
  amplitude 1 before the mixer. It drives the parametric CZ: a modulation at the difference of
  |11> and |02> (or |20>) swaps them, and a full swap adds a phase of about pi to |11>. Park it
  off its sweet spot, where the flux moves its frequency at the modulation's own frequency.
- Two driven transmons pick up their parked coupler's static ZZ, unless
  `should_simulate_static_zz = false`.
- If the instruments file lists an SPI rack, a dummy, the DC currents the calibrator sets on
  it move each coupler `flux_per_current` flux quanta an ampere, and its transmons'
  frequencies with it; without one, each coupler sits at its `flux_offset`, as at a current
  set and watched by hand.
- A measurement dephases the transmon without collapsing it.
- Its shots' levels and noise are fresh each time the device starts, unless the chip sets a
  `noise_seed`, with which its runs repeat.
- A CZ's flux pulse plays at its carrier's phase rounded to one of `flux_phase_bins` a turn,
  64 if left out, so that the shots whose phases run on share what they play: a population
  is then off by about 1e-3, well under a thousand shots' noise. `flux_phase_bins = 0` plays
  each exactly, at some 100 ms a shot of 20 CZs.
- It recalibrates with qrace-tuner as a chip on clusters does, from its calibration configs:
  the device config's VNA frequencies are the rough guesses the tuner sweeps around, so the
  chip's true frequencies must lie within its sweeps of them.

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

The test fixtures hold two simulated devices, `sim_1q`, a transmon, and
`sim_2q`, two and their coupler, with the dummy cluster they play behind and
the calibrator's configs to recalibrate them. Their seeds are what tergite-tuner found from the
rough guesses of `chip_calib_device_config.toml`; each recalibrates, in a minute or three, as a
device on clusters does: an interval after it starts, or as it starts where
`QRACE_RUNNER_SHOULD_RECALIBRATE_AT_START=true` (`crates/libs/executor/tests/recalibration.rs`
calibrates the two-qubit one from `sim_2q.rough.seed.toml`). To run `sim_2q`, from the root
of the project, with the `.env` and keys of the
[quick start](quick-start.md):

```shell
cp tests/fixtures/runner_config.simq2.toml runner_config.toml
cp tests/fixtures/sim_2q.seed.toml calibration.seed.toml
cp tests/fixtures/dummy-hardware-config.json hardware-config.json
cp tests/fixtures/dummy-instruments.yml instruments.yml
cp tests/fixtures/chip_calib_device_config.toml device_config.calib.toml
cp tests/fixtures/chip_node_config.toml node_config.calib.toml
cp tests/fixtures/dummy_spi_config.calib.toml spi_config.calib.toml
./dev/start_runner.sh
```
