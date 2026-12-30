# Moving from tergite-backend

`qrace-runner` grew out of [tergite-backend](https://github.com/tergite/tergite-backend) and does its work: the same REST
API, the same events to MSS, the same job files and the same database. It is one program and needs no Python, no Redis and
no other calibration software.

**It is a system of its own.** Its program, service, user, folders and port all differ, so both can be installed on one
computer. Only one of them may use the instruments at a time.

## What is called otherwise

| | tergite-backend | qrace-runner |
| --- | --- | --- |
| Settings | `BCC_…` | `QRACE_RUNNER_…` |
| The device's settings file | `BCC_BACKEND_SETTINGS` | `QRACE_RUNNER_CONFIG` |
| The instruments' settings file | `BCC_QUANTIFY_CONFIG_FILE` | `QRACE_RUNNER_HARDWARE_CONFIG_FILE` |
| The instruments' names and addresses | `BCC_QUANTIFY_METADATA_FILE` | `QRACE_RUNNER_INSTRUMENTS_FILE` |
| `CALIBRATOR` | the name of its tuner | `qrace-tuner`, or `none` |
| Port, unless set | 8000 | 8010 |
| Settings and configs | `/etc/bcc/<name>/` | `/etc/qrace-runner/<name>/` |
| Database, jobs, results and seed | `/var/lib/bcc/<name>/` | `/var/lib/qrace-runner/<name>/` |
| Private key, unless set | `private-bcc-key.pem` | `private-runner-key.pem` |
| The making of an instance | a program of its own | `qrace-runner provision <name>` |

`BCC_EXECUTOR_TYPE`, `BCC_SHOULD_RESTORE_CURRENTS` and `BCC_ARE_CLUSTERS_RESETTABLE` have no successor.

The options `--workers` and `--reload` are refused: one process serves requests on every processor, and a changed config is
read at the next start.

## How to move an instance

These steps are for a service on Linux, here called `loke`, of tergite-backend 2026.11 or 2026.12.

1. **Let the queue run empty**, as not every job under way can be carried over. Then stop the old service, and keep it
   from starting with the computer:

   ```text
   sudo systemctl disable --now bcc@loke
   ```

2. [Install qrace-runner](runner/deployment.md) and make an instance of the same name, on the port that MSS knows. If the
   package asks for an instance as it is installed, give it these values there and leave this command out:

   ```text
   sudo qrace-runner provision loke --port 8000 --mss-url https://mss.example.com
   ```

3. **Copy the configs** of the device over those of the new instance:

   | From `/etc/bcc/loke/` | To `/etc/qrace-runner/loke/` | |
   | --- | --- | --- |
   | `backend_config.toml` | `runner_config.toml` | as it is |
   | `quantify-config.json` | `hardware-config.json` | as it is |
   | `quantify-metadata.yml` | `instruments.yml` | as it is |
   | `spi_config.calib.toml` | the same name | as it is |
   | `device_config.calib.toml` | the same name | give each coupler what is said below |
   | `node_config.calib.toml` | none | keep the new one, and set in it what you had changed |

   - **Each coupler** in `device_config.calib.toml` needs its `control_qubit` and `target_qubit`, and
     `cz_mixer_frequency = 4.4e9` if its CZ plays through a 4.4 GHz mixer, which tergite-tuner took for granted.
   - **The old node config names nodes that `qrace-tuner` does not have**, such as `qubit_12_spectroscopy_pulsed`. The
     service starts with it all the same, and the first recalibration is refused.

4. **Copy the keys**, so that MSS and the runner go on trusting each other. The private key opens only with its old
   password:

   | From `/etc/bcc/loke/` | To `/etc/qrace-runner/loke/` |
   | --- | --- |
   | `private-bcc-key.pem` | `private-runner-key.pem` |
   | `public-bcc-key.pem` | `public-runner-key.pem` |
   | `public-mss-key.pem` | the same name |
   | `BCC_PRIVATE_KEY_PASSWORD` in `backend.env` | `QRACE_RUNNER_PRIVATE_KEY_PASSWORD` in `runner.env`; remove that line for a key without a password |

5. **Copy the calibration, and the bookings and results** if you want them. The database is brought up to date at the first
   start. The new service must own all of it, and be able to read its configs and keys:

   ```text
   sudo sh -c 'cd /var/lib/bcc/loke && cp -R calibration.seed.toml booking.db* storage /var/lib/qrace-runner/loke/'
   sudo chown -R qrace-runner:qrace-runner /var/lib/qrace-runner/loke
   sudo chgrp -R qrace-runner /etc/qrace-runner/loke
   sudo chmod -R g+rX /etc/qrace-runner/loke
   ```

6. **Carry over what you changed** in the old `backend.env`, under the names in the table above. A setting under a name that
   is not known is ignored without a word. Leave out paths into the old folders, which the new service may not read.
7. **Have the configs right before you start the service.** The next recalibration that tergite-backend had scheduled comes
   with its database: it starts by itself when it is due, or at once if that time has passed. Set
   `QRACE_RUNNER_CALIBRATOR=none` if it must wait.

   Then start the service, and see that the device comes online in MSS:

   ```text
   sudo systemctl enable --now qrace-runner@loke
   ```

8. **Let a full recalibration run** before any recipe. What tergite-tuner last found, beside the old seed, is not read: the
   first recalibration starts from the values in `device_config.calib.toml`. Until it has run, jobs use the seed you copied.

The old instance stays as it was. The way back is to disable the new service and enable the old one.

## What is new

- **A cloud of its own.** A runner can [connect to `qrace-cloud`](runner/cloud.md) in place of tergite-frontend.
- **Jobs without MSS.** An administrator can [register a client's public key](runner/auth.md#registered-clients).
- **Recipes**: chosen steps of a calibration, run by hand or on a schedule. See
  [Configuration](runner/configuration.md#recalibration-recipes).
- **An instance without root**: `qrace-runner provision <name> --folder .`.
- **A manual and completions**: `man qrace-runner`, and `qrace-runner completions <shell>`.

## What to expect

[A comparison](runner/rewrite_gains_and_costs.md) with the Python tergite-backend, on one computer with two devices and simulated instruments:

| | tergite-backend | qrace-runner |
| --- | --- | --- |
| Start until every worker is ready | 5.6 s | 0.05 s |
| Memory, idle | 796 MB | 75 MB |
| Upload to result, a short job | 84 ms | 60 ms |
| Queued jobs a second | 17.6 | 24.4 |

A job runs on the instruments for as long as it did.

The package for Debian and Ubuntu runs on Ubuntu 22.04, Debian 12 and later.
