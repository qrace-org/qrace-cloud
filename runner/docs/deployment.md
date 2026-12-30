# Deployment

How to install and run the backend on a machine that serves a device. To run it from a checkout
while developing, follow the [README's quick start](../README.md#quick-start) instead.

## Install as a service

Each release ships a deb (Linux amd64 and arm64) and a macOS installer (arm64). Both run devices on
Qblox clusters and simulated devices.

1. Install the package. The deb asks for a first instance: its name (which becomes its
   `DEFAULT_PREFIX`), its device, port and MSS URL.

   ```shell
   sudo apt install ./qrace-backend_<version>_amd64.deb
   ```

2. Create any other instance (or the first one on macOS, whose installer asks nothing).
   `--device` is `cluster` (the default), `sim_1q` (one simulated transmon) or `sim_2q` (two
   and their coupler). `--port` and `--mss-url` override the defaults.

   ```shell
   sudo qrace-backend provision lab1
   sudo qrace-backend provision sim1 --device sim_2q --port 8001
   ```

   `--folder` makes an instance of your own in a folder in place of a service, with no need of root:
   see the [README's quick start](../README.md#quick-start).

   `pip install "qrace[backend]"` installs the same program without root, for instances in folders.

3. Configure the instance:
   - edit its configs in `/etc/qrace-backend/<name>/`. Provisioning set `name` in its
     `backend_config.toml` to the instance's name; keep it so, as MSS refuses the events of a
     device whose name is not its backend's;
   - edit its starting calibration in `/var/lib/qrace-backend/<name>/calibration.seed.toml`, which
     recalibrations rewrite;
   - copy MSS's `public-mss-key.pem` into `/etc/qrace-backend/<name>/`, unless MSS runs on the same
     machine;
   - give MSS the `[[backends]]` entry and `public-backend-key.pem` that provisioning printed.

4. Start it, now and on every boot, and follow its log:

   ```shell
   sudo systemctl enable --now qrace-backend@lab1
   journalctl -u qrace-backend@lab1 -f
   ```

   On macOS:

   ```shell
   sudo launchctl bootstrap system /Library/LaunchDaemons/se.chalmersnextlabs.qrace-backend.lab1.plist
   sudo tail -f /usr/local/var/log/qrace-backend/lab1.log
   ```

| Path (Linux) | Holds |
| --- | --- |
| `/etc/qrace-backend/<name>/` | `backend.env`, the key pair, the device configs; read-only to the service |
| `/var/lib/qrace-backend/<name>/` | the calibration seed, the database, jobs and results |

On macOS the same folders are under `/usr/local/`, and a LaunchDaemon runs each instance.

The deb runs on Ubuntu 22.04, Debian 12 and later.

## Build from source

Without the packages, build the `qrace-backend` binary with [Rust](https://rustup.rs) (the version
`Cargo.toml` names, or newer) and a C compiler.
This runs the backend in the foreground, not as a service.

```shell
cargo install --locked \
  --git https://github.com/qrace-org/qrace --tag v<version> qrace-backend
qrace-backend start --env-file backend.env
```

`cargo uninstall qrace-backend` removes it. In a checkout, `cargo build --release -p qrace-backend` builds
`target/release/qrace-backend`.

Installed outside a checkout, the default paths of the other files do not exist, so the env
file must give each of them as an absolute path, as `qrace-backend provision` writes them:
`QRACE_BACKEND_STORAGE_ROOT`, `QRACE_BACKEND_BOOKING_DB_URL`, `QRACE_BACKEND_PRIVATE_KEY_FILE`, `QRACE_BACKEND_MSS_PUBLIC_KEY_PATH`,
`QRACE_BACKEND_CONFIG`, `QRACE_BACKEND_CALIBRATION_SEED`, `QRACE_BACKEND_HARDWARE_CONFIG_FILE`,
`QRACE_BACKEND_INSTRUMENTS_FILE` and the three `QRACE_BACKEND_CALIBRATION_*_CONFIG_FILE`s.

## The `qrace-backend` command

| Command | Runs |
| --- | --- |
| `qrace-backend start` (the default) | the API, a heavy worker per device and `--light-workers` light workers (default 1); restarts a worker that stops alone, and stops them all if the API stops |
| `qrace-backend serve` | the API alone |
| `qrace-backend worker --kind heavy` / `--kind light` | one worker alone |
| `qrace-backend check-gate-level <env files>` | a check of devices' configs for gate-level jobs, without their instruments |
| `qrace-backend provision <name>` | the creation of an instance: a service as root, or one of your own in `--folder` |

`start` and `serve` take `--port`, `--host` and `--forwarded-allow-ips`. The API is one process
that serves requests on every processor. Restart it to read a changed config.

`qrace backend <command>` does the same where `qrace` is installed. `qrace-backend <command> --help`
and `man qrace-backend` tell each command's options, and `qrace-backend completions <shell>` prints
what completes them in bash, zsh or fish; the packages install the manual and the completions.

`qrace-backend` reads the env file named by `--env-file` or `QRACE_BACKEND_ENV_FILE`, or else the `.env` in the
folder it starts in.

## Serve several devices from one process

Give each device's env file:

```shell
qrace-backend start --env-file loke.env --env-file thor.env
```

or name them in `QRACE_BACKEND_ENV_FILE`:

```shell
QRACE_BACKEND_ENV_FILE="$PWD/loke.env:$PWD/thor.env" qrace-backend start
```

- Each device's API is under its `DEFAULT_PREFIX`: `http://localhost:8010/loke/bookings`. A
  path naming no device reaches the first one.
- Each device gets its own heavy worker; the light workers serve every device.
- In the environment, `QRACE_BACKEND_<NAME>` (say `QRACE_BACKEND_MAX_IDLE_TIME`) overrides every device's env
  file, and `QRACE_BACKEND_<PREFIX>_<NAME>` (say `QRACE_BACKEND_LOKE_MAX_IDLE_TIME`) overrides one device's.

## Build the packages

The deb and the macOS installer install the `qrace-backend` binary, which `pkg/build.sh` builds into
`build/qrace-backend` for the machine's own OS and architecture, in a few minutes. It needs what
[building from source](#build-from-source) needs; `pkg/build-linux.sh` installs that in a
container. `pkg/package.sh deb` makes the deb from it, with nfpm in docker, and
`VERSION=<version> pkg/macos/build.sh` the macOS installer.

```shell
pkg/build.sh
QRACE_BACKEND_ENV_FILE="$PWD/.env" build/qrace-backend/qrace-backend start
```

Then install the package, and try it with `pkg/smoke-test.sh`.
