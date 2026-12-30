# A runner alone

A runner works without a cloud. This starts one with a simulated chip of two qubits, for this computer only.

Install the program as [the tutorial](../tutorial.md#1-install) says, or [build it from a
checkout](../../../CONTRIBUTING.md#set-up). Then make an instance in this folder: its settings, its keys, the configs of the chip,
and a key for you:

```shell
qrace-runner provision sim_2q --device sim_2q --folder .
```

Start it. Without `--host 127.0.0.1` it answers other computers too:

```shell
qrace-runner start --host 127.0.0.1 --env-file sim_2q/runner.env
```

<http://localhost:8010/docs> describes its API. You can send it circuits from this computer as
[the client](auth.md#registered-clients) `me`, with the key `sim_2q/client.key`:

```python
from qrace import Provider, QuantumCircuit, transpile

backend = Provider.with_key("http://localhost:8010", "me", "sim_2q/client.key").get_backend("sim_2q")
circuit = QuantumCircuit(2).h(0).cx(0, 1).measure_all()
job = backend.run(transpile(circuit, backend.target()).circuit, shots=1000)
print(job.result().get_counts())
```

## With tergite-frontend

To use it with an MSS on this computer, copy MSS's `public-mss-key.pem` into `sim_2q`, and give MSS
`sim_2q/public-runner-key.pem` and a `[[backends]]` entry named `sim_2q` at `http://127.0.0.1:8010`, where tergite-frontend's
example config has port 8000: see its [quick start](https://github.com/tergite/tergite-frontend#quick-start). Without MSS the
runner keeps its events, and sends them once MSS is up.

## Where to go next

- [Deployment](deployment.md) makes the runner a service.
- [Configuration](configuration.md) gives it real instruments.
- [Sharing through a cloud](cloud.md) connects it to one.
