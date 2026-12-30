# qrace-cloud

A server that puts many chips behind one interface, to which people send jobs over the internet. They sign in to it, and send
their circuits from [`qrace-sdk`](../qrace-sdk), or from any program through [its API](./docs/languages.md).

Each chip has a [`qrace-backend`](../qrace-backend) that runs its jobs. A chip with its backend is a **device** in these pages.
The backends connect to the cloud, and it never connects to them, so they open no port.

- [A chip for others to use](./docs/getting-started.md): a tutorial, on one computer
- [Deployment](./docs/deployment.md): on the internet, as a service
- [Configuration](./docs/configuration.md)
- [Design](./docs/design.md): what it does, and how its parts fit
- [In each language](./docs/languages.md)
- [How to contribute](./CONTRIBUTING.md)

[Installing](../docs/src/installing.md) says how to get it. With Rust, this builds the program `qrace-cloud`:

```shell
cargo install --git https://github.com/qrace-org/qrace --tag v2027.1.0-rc.5 qrace-cloud
```

It began as [tergite-frontend](https://github.com/tergite/tergite-frontend), whose history is in this repository, and is
written anew in Rust. It has an API only; its web pages will be a project of their own, `qrace-ui`.

It is a part of [qrace](../README.md), under the [Apache License 2.0](./LICENSE).
