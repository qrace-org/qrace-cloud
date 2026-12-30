# <img src="docs/src/logo.svg" width="40" align="absmiddle" alt=""> qrace-cloud

Quantum computers for many people, at one address. They sign in, choose a chip, book it and send it circuits, from the web pages or
from their programs.

![Who connects to a cloud, and what it keeps](docs/src/cloud/drawings/cloud.svg)

| Program | What it does | Where it runs |
| --- | --- | --- |
| `qrace-cloud` | People, projects, bookings, jobs and their results, with the web pages | One server on the internet |
| `qrace-runner` | Runs jobs on a chip and calibrates it, with Qblox instruments or a simulated chip | Beside each chip |

A runner connects to the cloud, and never the other way round, so a laboratory opens no port. It also works alone, or with
[tergite-frontend](https://github.com/tergite/tergite-frontend).

## Install

[Each release](https://github.com/qrace-org/qrace-cloud/releases) has a package of each for Debian and Ubuntu, which makes it a
service, and an archive with both for macOS, to try them:

```shell
sudo apt install ./qrace-cloud_<version>_amd64.deb
sudo apt install ./qrace-runner_<version>_amd64.deb
```

You need no quantum computer to try it: [the tutorial](./docs/src/tutorial.md) runs all of it on one computer, with a simulated
chip.

## Documentation

It is at <https://qrace-org.github.io/qrace-cloud/latest/>, and in this repository:

- [A quantum computer for others to use](./docs/src/tutorial.md), a tutorial
- [How it works together](./docs/src/how-it-works.md)
- The cloud: [deployment](./docs/src/cloud/deployment.md) and [configuration](./docs/src/cloud/configuration.md)
- The runner: [deployment](./docs/src/runner/deployment.md) and [configuration](./docs/src/runner/configuration.md)
- [Moving from tergite-backend](./docs/src/moving-from-tergite-backend.md)
- [The roadmap](./ROADMAP.md) and [the changelog](./CHANGELOG.md)
- [How to contribute](./CONTRIBUTING.md)

To build and send circuits from a program, use the toolkit [qrace](https://github.com/qrace-org/qrace).

## Credits and licence

qrace-cloud is made by [Chalmers Next Labs AB](https://chalmersnextlabs.se) and builds on
[the work of many others](./CREDITS.md). It is under the [Apache License 2.0](./LICENSE). Write to
contact@quantum.chalmersnextlabs.se.

It was sponsored by the [Knut and Alice Wallenberg Foundation](https://kaw.wallenberg.org/en) under the
[Wallenberg Center for Quantum Technology (WACQT)](https://www.chalmers.se/en/centres/wacqt/) at
[Chalmers University of Technology](https://www.chalmers.se), by the
[Nordic e-Infrastructure Collaboration (NeIC)](https://neic.no) and [NordForsk](https://www.nordforsk.org/sv) under the
[NordIQuEst](https://neic.no/nordiquest/) project, and by the European Union's
[Horizon Europe](https://research-and-innovation.ec.europa.eu/funding/funding-opportunities/funding-programmes-and-open-calls/horizon-europe_en)
under the [OpenSuperQ](https://cordis.europa.eu/project/id/820363) and [OpenSuperQPlus](https://opensuperqplus.eu/)
projects.
