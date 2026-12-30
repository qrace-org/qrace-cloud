# qrace-cloud for Swift

The Swift package of qrace-cloud, for Swift 6.2. It asks a cloud for its devices, bookings, projects and jobs, and runs a
cloud of one's own. Circuits are sent with qrace's own package, `Qrace`.

> [Installing](https://qrace-org.github.io/qrace/latest/installing.html#swift) has the `Package.swift` to use it with.

```swift,ignore
import QraceCloud

let cloud = try Cloud(url: "https://cloud.example.com", token: "qrace_...")

let answer = try await cloud.call("list_devices") as? [String: Any]
for device in answer?["data"] as? [[String: Any]] ?? [] {
    print(device["name"]!, device["is_online"] as? Bool == true ? "is online" : "is offline")
}

try await cloud.call(
    "create_booking", ["name": "loke", "starts_at": "2027-02-01T09:00:00Z", "ends_at": "2027-02-01T10:00:00Z"])
try await cloud.download("get_data", to: "job.npz", ["id": "5655b4b8-a589-4b8b-89eb-5204625c141a"])
```

Arguments and answers are what Foundation's `JSONSerialization` has for JSON: dictionaries, arrays, texts, numbers and
booleans.

Each operation has the name that
[the description of the API](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/openapi/openapi.json) has for it.
`listOperations()` lists them with what each takes. One that the cloud refuses throws a `CloudError`, whose `kind` says why.

`CloudServer` is a cloud for as long as a program runs, to try it or to test with:

```swift
import QraceCloud

let config = """
    server.url = "http://127.0.0.1:8012"
    database.url = "sqlite://cloud.db"
    accounts.admins = ["ada@example.com"]
    """

let server = try await CloudServer(config: config)
let token = try await createToken(config: config, email: "ada@example.com", isForEverything: true)
print(try await Cloud(url: server.url, token: token).call("get_me") ?? "nobody")
try await server.stop()
```

One that is to stay is run by `qrace cloud start`.
[Its configuration](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/docs/configuration.md) has all there is to set.

| Folder | What it is |
| --- | --- |
| `Sources/QraceCloud/` | The package, written by hand over the low layer |
| `generated/` | The low layer, from qrace-control's wrapper generator. Do not edit it: `CONTRIBUTING.md` says how it is made |
| `lib/` | The library with its C header, an artifact bundle, built by `scripts/build-library.sh` |

Build and test it with a Rust toolchain and Swift 6.2:

```sh
scripts/test.sh
```
