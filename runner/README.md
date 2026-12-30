# qrace-backend

Runs quantum jobs on devices controlled by Qblox clusters, or on simulated devices. It compiles each job with
[qrace-control](../qrace-control), keeps the devices calibrated with [qrace-tuner](../qrace-tuner), and answers to
MSS, the server of [tergite-frontend](https://github.com/tergite/tergite-frontend), or to its clients directly.

![The processes of qrace-backend and what they talk to](docs/drawings/backend.svg)

## Dependencies

To build it from a checkout:

- [Rust](https://rustup.rs), 1.94 or newer
- a C compiler
- [git](https://git-scm.com/downloads) and OpenSSL, which macOS and most Linux distributions come with

## Quick Start

This starts the backend from a checkout with a simulated two-qubit device, `sim_2q`, so it needs
no hardware. To install it as a service instead, see [docs/deployment.md](./docs/deployment.md).

- Clone the repo

```shell
git clone https://github.com/qrace-org/qrace.git
cd qrace/qrace-backend
```

- Build `qrace-backend`, which takes a few minutes the first time

```shell
cargo build --release --locked -p qrace-backend
pkg/share.sh target/share/qrace-backend
```

- Make an instance in this folder: its settings, its keys, the configs of the simulated device, and a key for you

```shell
target/release/qrace-backend provision sim_2q --device sim_2q --folder .
```

- Start it, for this computer alone: without `--host 127.0.0.1` it answers other computers too

```shell
target/release/qrace-backend start --host 127.0.0.1 --env-file sim_2q/backend.env
```

- Open [http://localhost:8010/docs](http://localhost:8010/docs) to see the interactive API docs.

You can send it circuits from this computer as [the client](./docs/auth.md#registered-clients) `me`, with the key
`sim_2q/client.key`.

To use it with an MSS on this computer, copy MSS's `public-mss-key.pem` into `sim_2q`, and give MSS
`sim_2q/public-backend-key.pem` and a `[[backends]]` entry named `sim_2q` at `http://127.0.0.1:8010`, where
tergite-frontend's example config has port 8000: see its
[Quick Start](https://github.com/tergite/tergite-frontend#quick-start). Without MSS the backend keeps its events, and
sends them once MSS is up.
To run a real device on Qblox clusters, see [docs/configuration.md](./docs/configuration.md).

## Documentation

| Document | Read it to |
| --- | --- |
| [docs/design.md](./docs/design.md) | understand how the backend is built, before changing it |
| [CONTRIBUTING.md](./CONTRIBUTING.md) | run the tests and follow the code conventions |
| [docs/configuration.md](./docs/configuration.md) | configure a device, real or simulated |
| [docs/deployment.md](./docs/deployment.md) | install and run the backend as a service |
| [docs/how_circuits_run.md](./docs/how_circuits_run.md) | know what the backend does to a circuit that can change its results |
| [docs/booking_and_queuing.md](./docs/booking_and_queuing.md) | know how bookings decide which job runs |
| [docs/rewrite_gains_and_costs.md](./docs/rewrite_gains_and_costs.md) | know what rewriting the backend in Rust gained and cost |
| [docs/](./docs) | dig into the internals: the dispatcher, MSS events, auth, executors |

It is a part of [qrace](../README.md), under the [Apache License 2.0](./LICENSE.txt).
