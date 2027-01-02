# Deployment

How to install and run the runner on a machine that serves a device. To run it in a folder of your
own instead, follow the [quick start](quick-start.md).

## Install as a service

Each release has a package for Ubuntu 22.04, Debian 12 and later, on x86_64 and arm64. It runs devices on Qblox clusters
and simulated devices.

1. Check the package with the release's `SHA256SUMS`, and install it. It asks for a first instance: its name (which becomes its
   `QRACE_RUNNER_DEFAULT_PREFIX`), its device and its port.

   ```shell
   sha256sum --check --ignore-missing SHA256SUMS
   sudo apt install ./qrace-runner_<version>_amd64.deb
   ```

2. Create any other instance.
   `--device` is `cluster` (the default), `sim_1q` (one simulated transmon) or `sim_2q` (two
   and their coupler). `--port` overrides the default.

   ```shell
   sudo qrace-runner provision lab1
   sudo qrace-runner provision sim1 --device sim_2q --port 8001
   ```

   `--twin-of <env file>` in place of `--device` makes the [digital twin](configuration.md#digital-twins) of a real device.

   `--folder` makes an instance of your own in a folder in place of a service, with no need of root:
   see the [quick start](quick-start.md).

3. Configure the instance:
   - look through `/etc/qrace-runner/<name>/runner.env`, which has every setting with what it does and its recommended value;
   - edit its configs in `/etc/qrace-runner/<name>/`. Provisioning set `name` in its
     `runner_config.toml` to the instance's name; keep it so, as a cloud refuses the events of a
     device whose name is not its runner's;
   - edit its starting calibration in `/var/lib/qrace-runner/<name>/calibration.seed.toml`, which
     recalibrations rewrite;
   - let people use it, [through a cloud](cloud.md) or [with keys of their own](auth.md#registered-clients).

4. Start it, now and on every boot, and follow its log:

   ```shell
   sudo systemctl enable --now qrace-runner@lab1
   journalctl -u qrace-runner@lab1 -f
   ```

| Path | Holds |
| --- | --- |
| `/etc/qrace-runner/<name>/` | `runner.env`, the key pair, the device configs; read-only to the service |
| `/var/lib/qrace-runner/<name>/` | the calibration seed, the database, jobs and results |

An upgrade restarts the instances that run, and changes none of these files. Removing the package leaves them too.

### Let an older simulated chip take pulses

A simulated chip that was made with 2027.1.0 refuses pulse-level jobs, also after an upgrade, as its config sets no
[limits](configuration.md#pulse-level-limits). Add these lines to the end of `/etc/qrace-runner/<name>/runner_config.toml`:

```toml
[pulse_limits]
max_amplitude = { drive = 1.0, readout = 1.0, coupler = 1.0 }
max_frequency_offset = 400e6
max_energy_per_shot = { drive = 1e-4, readout = 1e-4, coupler = 1e-4 }
max_energy_per_job = { drive = 10.0, readout = 10.0, coupler = 10.0 }
max_pulse_duration = 500e-6
max_samples_per_waveform = 16384
max_capture_duration = 16e-6
```

Then restart it:

```shell
sudo systemctl restart qrace-runner@<name>
```

These limits are as wide as the instruments play, so they are for simulated chips alone.

### Encrypt the swap space

The key that opens the jobs of [encrypted projects](cloud.md#jobs-of-encrypted-projects) and what they measure are in memory only, which the
computer may write to its swap space. Turn that off, or encrypt it with a key that is made at each start, in `/etc/crypttab`:

```text
swap  /dev/<partition>  /dev/urandom  swap,cipher=aes-xts-plain64,size=512
```

and use `/dev/mapper/swap` in `/etc/fstab`. The service turns off core dumps itself.

### Delete an instance

This stops the instance `lab1` and deletes all that it keeps: its key, its calibration, and its bookings, jobs and results. It
touches no other instance and no other program. A PostgreSQL database that `QRACE_RUNNER_BOOKING_DB_URL` names is dropped apart. The
log stays in the journal for as long as the computer keeps that.

```shell
sudo systemctl disable --now qrace-runner@lab1
sudo rm -r /etc/qrace-runner/lab1 /var/lib/qrace-runner/lab1
```

## Try it on a Mac

Each release has an archive with the runner and the cloud for macOS 13 or later on Apple silicon. It is for trying them, with
instances in folders: there is no service.

```shell
curl -LO https://github.com/qrace-org/qrace-cloud/releases/download/v<version>/qrace-cloud-<version>-macos-arm64.tar.gz
tar xzf qrace-cloud-<version>-macos-arm64.tar.gz
export PATH="$PWD/qrace-cloud-<version>-macos-arm64/bin:$PATH"
qrace-runner provision sim_2q --device sim_2q --folder .
```

If you download it with a browser, macOS refuses the programs until you allow them, in System Settings under Privacy & Security.

## Build from source

Without the packages, build the `qrace-runner` binary with [Rust](https://rustup.rs) (the version
`Cargo.toml` names, or newer) and a C compiler.
This runs the runner in the foreground, not as a service.

```shell
cargo install --locked \
  --git https://github.com/qrace-org/qrace-cloud --tag v<version> qrace-runner
qrace-runner start --env-file runner.env
```

`cargo uninstall qrace-runner` removes it. In a checkout, `cargo build --release` builds
`target/release/qrace-runner`.

Installed outside a checkout, the default paths of the other files do not exist, so the env
file must give each of them as an absolute path, as `qrace-runner provision` writes them:
`QRACE_RUNNER_STORAGE_ROOT`, `QRACE_RUNNER_BOOKING_DB_URL`, `QRACE_RUNNER_PRIVATE_KEY_FILE`,
`QRACE_RUNNER_CONFIG`, `QRACE_RUNNER_CALIBRATION_SEED`, `QRACE_RUNNER_HARDWARE_CONFIG_FILE`,
`QRACE_RUNNER_INSTRUMENTS_FILE` and the three `QRACE_RUNNER_CALIBRATION_*_CONFIG_FILE`s.

## The `qrace-runner` command

| Command | Runs |
| --- | --- |
| `qrace-runner start` (the default) | the API, a heavy worker per device and `--light-workers` light workers (default 1); restarts a worker that stops alone, and stops them all if the API stops |
| `qrace-runner serve` | the API alone |
| `qrace-runner worker --kind heavy` / `--kind light` | one worker alone |
| `qrace-runner check-gate-level <env files>` | a check of devices' configs for gate-level jobs, without their instruments |
| `qrace-runner provision <name>` | the creation of an instance: a service as root, or one of your own in `--folder` |
| `qrace-runner register --url <address>` | the [registration](cloud.md#register-it) with a cloud, and the creation of the instance if there is none |

`start` and `serve` take `--port`, `--host` and `--forwarded-allow-ips`. The API is one process
that serves requests on every processor. Restart it to read a changed config.

`qrace-runner <command> --help` and `man qrace-runner` tell each command's options, and `qrace-runner completions <shell>` prints
what completes them in bash, zsh or fish; the packages install the manual and the completions.

`qrace-runner` reads the env file named by `--env-file` or `QRACE_RUNNER_ENV_FILE`, or else the `.env` in the
folder it starts in.

## Serve several devices from one process

Give each device's env file:

```shell
qrace-runner start --env-file loke.env --env-file thor.env
```

or name them in `QRACE_RUNNER_ENV_FILE`:

```shell
QRACE_RUNNER_ENV_FILE="$PWD/loke.env:$PWD/thor.env" qrace-runner start
```

- Each device's API is under its `QRACE_RUNNER_DEFAULT_PREFIX`: `http://localhost:8010/loke/bookings`. A
  path naming no device reaches the first one.
- Each device gets its own heavy worker; the light workers serve every device.
- In the environment, `QRACE_RUNNER_<NAME>` (say `QRACE_RUNNER_MAX_IDLE_TIME`) overrides every device's env
  file, and `QRACE_RUNNER_<PREFIX>_<NAME>` (say `QRACE_RUNNER_LOKE_MAX_IDLE_TIME`) overrides one device's.
