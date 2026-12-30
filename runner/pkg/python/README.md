# qrace-backend

Runs quantum circuits on a quantum computer, or on a simulated one: a server that takes OpenQASM 3 programs as jobs.
It is the program itself, for Linux and macOS, and needs no Python to run.

```shell
pip install "qrace[backend]"
qrace backend provision sim_2q --device sim_2q --folder .
qrace backend start --host 127.0.0.1 --env-file sim_2q/backend.env
```

That starts two simulated qubits, which this computer can use as the client `me` with the key `sim_2q/client.key`.
