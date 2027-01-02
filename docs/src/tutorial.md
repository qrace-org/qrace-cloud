# Tutorial

In a quarter of an hour you start a cloud and a runner with a simulated chip on your own computer, connect the two, sign in, and
send a circuit through the cloud as somebody else. A real cloud is set up in the same steps, on a server of its own.

You need a Mac with Apple silicon or Linux, `curl`, and Python 3.10 or later for the circuit.

## 1. Install

Download the files for your computer from [the newest release](https://github.com/qrace-org/qrace-cloud/releases).

On a Mac, unpack the archive and put its programs on the path of your terminal:

```shell
tar xzf qrace-cloud-<version>-macos-arm64.tar.gz
export PATH="$PWD/qrace-cloud-<version>-macos-arm64/bin:$PATH"
```

On Debian or Ubuntu, install both packages. The runner's asks for the name of a first instance: leave it empty here.

```shell
sudo apt install ./qrace-cloud_<version>_amd64.deb ./qrace-runner_<version>_amd64.deb
```

Do all that follows in one new folder. On a Mac, set the path in each new terminal.

## 2. Start the cloud

A cloud needs to know its address, and where its database and its web pages are. Save this as `cloud.toml`. On a Mac, `pages` is
`<the unpacked folder>/share/qrace-cloud/pages`:

```toml
server = { url = "http://127.0.0.1:8012", folder = "cloud-files", pages = "/usr/share/qrace-cloud/pages" }
database.url = "sqlite://cloud.db"

[accounts]
admins = ["ada@example.com"]
# The seconds on the chips that each new user gets.
qpu_seconds = 60
```

Start it in another terminal, in the same folder:

```shell
qrace-cloud start
```

## 3. Connect a chip

Add a chip to the cloud:

```shell
qrace-cloud new-chip sim_2q
```

This prints the command that makes a computer the runner of the chip, once. Run it with `--device sim_2q --folder .` after it, for a
simulated chip of two qubits in the new folder `sim_2q`:

```shell
qrace-runner register --url http://127.0.0.1:8012 --token <token> --fingerprint <fingerprint> --device sim_2q --folder .
```

Start the runner in a third terminal:

```shell
qrace-runner start --host 127.0.0.1 --env-file sim_2q/runner.env
```

It connects to the cloud, and never the other way round. So a laboratory opens no port to the internet.

## 4. Sign in

People sign in to a cloud with their university or company. This one has no such login yet, so have it print an address that
signs your browser in once:

```shell
qrace-cloud sign-in bob@example.com
```

Open the address. The page **Chips** lists `sim_2q`, online. A click on it shows its parameters:

![The page of a chip](pages/pictures/chip.png)

Book it for a while on its calendar if you like:

![The bookings of a chip in a week](pages/pictures/bookings.png)

## 5. Send a circuit

Bob makes a token for a program, on the page **Tokens** or in the terminal:

```shell
qrace-cloud token bob@example.com > bob.token
```

The toolkit [qrace](https://qrace-org.github.io/qrace/latest/) builds and sends circuits:

```shell
python3 -m venv .venv
. .venv/bin/activate
pip install qrace
```

Save this as `share.py`:

```python
from pathlib import Path

from qrace import Provider, QuantumCircuit, transpile

token = Path("bob.token").read_text().strip()
backend = Provider("http://127.0.0.1:8012/api/v1", token).get_backend("sim_2q")

circuit = QuantumCircuit(2).h(0).cx(0, 1).measure_all()
job = backend.run(transpile(circuit, backend.target()).circuit, shots=1000)
print(job.result().get_counts())
```

```shell
python share.py
```

```text
{'00': 473, '01': 15, '10': 19, '11': 493}
```

The two qubits agree nearly always, as they should: they are entangled, and the chip errs now and then. Bob never talked to the
runner, and the runner does not know him. The cloud passed the circuit on, kept the result, and took the time that it ran from the
project that is only his.

The page **Run** does the same without a program. **Example** gives a circuit, and **Run** sends it. Circuits stay there as
files, which the members of a project can write together:

![The page Run: a circuit is opened, drawn and sent, and has its counts and its raw data](pages/pictures/run.gif)

## 6. Give more time

Bob has 60 seconds. For more, he asks on the page **Requests**. Sign in as Ada, the administrator, in another browser or a private
window:

```shell
qrace-cloud sign-in ada@example.com
```

She finds the request under **Approvals**, and Bob gets a notification with her answer.

## Where to go next

- Stop both programs with Ctrl+C, and delete the folder to remove all that this page made.
- [How it works together](how-it-works.md) shows which computer runs what, and who may send a job.
- **From a program**, also [book the chip](https://qrace-org.github.io/qrace/latest/sdk/reference/provider.html#bookings) and
  [ask for time](https://qrace-org.github.io/qrace/latest/sdk/reference/provider.html#projects-and-their-time), with a token that
  is for no project.
- **For a real cloud**, [deploy it](cloud/deployment.md) as a service, and let people [sign in](cloud/configuration.md#signing-in).
- **For a real chip**, [deploy a runner](runner/deployment.md) beside it, and [connect it](runner/cloud.md).
