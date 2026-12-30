# A chip for others to use

In ten minutes you start a cloud and a backend with a simulated chip on your own computer, connect the two, and send a circuit
through the cloud as someone who has only a token. A real cloud is set up in the same steps, on a server of its own.

You need what [the first tutorial](../../docs/src/tutorial.md) needs, and `curl`.

## 1. Install, and make a device

```shell
python3 -m venv qrace-sharing
. qrace-sharing/bin/activate
pip install "qrace[all]"
qrace backend provision sim_2q --device sim_2q --folder .
```

The new folder `sim_2q` holds the settings of a backend and its keys.

## 2. Start a cloud

A cloud needs to know its address, where its database is, and the public key of each device that it shares. Save this as
`cloud.toml`:

```toml
server = { url = "http://127.0.0.1:8012", folder = "cloud-files" }
database.url = "sqlite://cloud.db"

[accounts]
admins = ["ada@example.com"]
# The seconds on the devices that each new user gets.
qpu_seconds = 60

[[devices]]
name = "sim_2q"
public_key = "sim_2q/public-backend-key.pem"
```

Start it in another terminal, in the same folder and with the same environment active:

```shell,background,port-8012
qrace cloud start
```

## 3. Connect the backend

The backend needs the address of the cloud, and the cloud's public key in place of the one it was made with:

```shell
curl --silent --fail --output sim_2q/public-mss-key.pem http://127.0.0.1:8012/api/v1/public-key
echo "QRACE_BACKEND_CLOUD_URL=http://127.0.0.1:8012/api/v1" >> sim_2q/backend.env
```

Start it in a third terminal:

```shell,background,port-8010
qrace backend start --host 127.0.0.1 --env-file sim_2q/backend.env
```

It connects to the cloud, and never the other way round. So a laboratory opens no port to the internet.

## 4. Send a circuit through the cloud

People sign in to a cloud with their university or company, and make a token for their programs. This cloud has no such login
yet, so whoever runs it makes the token:

```shell
qrace cloud token bob@example.com > bob.token
```

Save this as `share.py`:

```python
import time
from pathlib import Path

from qrace import Provider, QuantumCircuit, transpile
from qrace.cloud import Cloud

url = "http://127.0.0.1:8012"
token = Path("bob.token").read_text().strip()

cloud = Cloud(url, token)
while not cloud.call("get_device", name="sim_2q")["is_online"]:
    time.sleep(0.5)

backend = Provider(f"{url}/api/v1", token).get_backend("sim_2q")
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

Bob never talked to the backend, and the backend does not know him. The cloud passed the circuit on, kept the result, and took
the time that it ran from the project that is only his.

## 5. Look after it

An administrator does the rest: gives projects more time, announces when a device is away, or switches it off. A token for
everything lets a program do it. Save this as `manage.py`:

```python
from pathlib import Path

from qrace.cloud import Cloud, list_operations

cloud = Cloud("http://127.0.0.1:8012", Path("ada.token").read_text().strip())

cloud.call("create_project", name="Bell pairs", owner_email="bob@example.com", qpu_seconds=600)
for project in cloud.call("list_projects", all=True)["data"]:
    print(f"{project['name']} has {project['qpu_seconds']:.3f} seconds left")
print(f"a cloud can be asked {len(list_operations())} things")
```

```shell
qrace cloud token ada@example.com --everything > ada.token
python manage.py
```

```text
ada@example.com has 60.000 seconds left
Bell pairs has 600.000 seconds left
bob@example.com has 58.767 seconds left
a cloud can be asked 60 things
```

## Where to go next

- Stop both with Ctrl+C, and delete the folder to remove all that this page made.
- [Installing](../../docs/src/installing.md) has a package for Debian and Ubuntu that makes the cloud a service.
- [Configuration](configuration.md) lets people sign in, sends mail, and says how long things are kept.
- [Design](design.md) says what the cloud does with people, projects, jobs and bookings.
- [Each language](languages.md) asks a cloud as the Python programs above do.
