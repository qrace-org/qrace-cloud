# qrace-cloud for Python

The Python package of qrace-cloud. It asks a cloud for its devices, bookings, projects and jobs, and runs a cloud of one's
own. Circuits are sent with [`qrace`](https://pypi.org/project/qrace/) itself.

> Install it with `pip install "qrace[cloud]"`.

```python
from qrace.cloud import Cloud

cloud = Cloud("https://cloud.example.com", token="qrace_...")

for device in cloud.call("list_devices")["data"]:
    print(device["name"], "is online" if device["is_online"] else "is offline")

cloud.call(
    "create_booking", name="loke", starts_at="2027-02-01T09:00:00Z", ends_at="2027-02-01T10:00:00Z"
)
cloud.download("get_data", "job.npz", id="5655b4b8-a589-4b8b-89eb-5204625c141a")
```

Each operation has the name that [the description of the API](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/openapi/openapi.json)
has for it. `list_operations()` lists them with what each takes. One that the cloud refuses raises a `CloudError`, whose
`kind` says why.

`CloudServer` is a cloud for as long as a program runs, to try it or to test with:

```python
from qrace.cloud import Cloud, CloudServer, create_token

config = """
server.url = "http://127.0.0.1:8012"
database.url = "sqlite://cloud.db"
accounts.admins = ["ada@example.com"]
"""

with CloudServer(config) as server:
    token = create_token(config, "ada@example.com", is_for_everything=True)
    print(Cloud(server.url, token).call("get_me"))
```

One that is to stay is run by `qrace cloud start`, which is in this package too.
[Its configuration](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/docs/configuration.md) has all there is to set.
