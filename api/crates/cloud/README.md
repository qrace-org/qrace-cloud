# qrace-cloud

A server that puts many chips behind one interface, to which people send jobs over the internet. They sign in to it, and send
their circuits with [`qrace`](https://crates.io/crates/qrace), or with any program through its API.

```shell
cargo install --git https://github.com/qrace-org/qrace --tag v2027.1.0-rc.5 qrace-cloud
qrace-cloud --help
```

[A tutorial](https://qrace-org.github.io/qrace/latest/cloud/getting-started.html) starts one on your computer, and
[Deployment](https://qrace-org.github.io/qrace/latest/cloud/deployment.html) says how to run one on the internet. A program can
run one too, for as long as it needs it, and ask it with [`qrace-cloud-client`](https://crates.io/crates/qrace-cloud-client), as
[this example](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/crates/client/examples/share_time.rs) does.
