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

## Where to go next

- [Deployment](deployment.md) makes the runner a service.
- [Configuration](configuration.md) gives it real instruments.
- [Sharing through a cloud](cloud.md) connects it to one.
