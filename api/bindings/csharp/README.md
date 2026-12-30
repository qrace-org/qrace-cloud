# qrace-cloud for .NET

It asks a cloud for its devices, bookings, projects and jobs, and runs a cloud of one's own, in .NET 8 or later. Circuits
are sent with the package `Qrace` itself.

> Every release has this package: [Installing](https://qrace-org.github.io/qrace/latest/installing.html) says how to get it.

```csharp
using Qrace.Cloud;

using var cloud = new Cloud("https://cloud.example.com", token: "qrace_...");

foreach (var device in cloud.Call("list_devices")!["data"]!.AsArray())
{
    Console.WriteLine($"{device!["name"]} is {((bool)device["is_online"]! ? "online" : "offline")}");
}

cloud.Call("create_booking", new
{
    name = "loke",
    starts_at = "2027-02-01T09:00:00Z",
    ends_at = "2027-02-01T10:00:00Z",
});
cloud.Download("get_data", "job.npz", new { id = "5655b4b8-a589-4b8b-89eb-5204625c141a" });
```

Each operation has the name that [the description of the API](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/openapi/openapi.json)
has for it. `Cloud.ListOperations()` lists them with what each takes. One that the cloud refuses throws a `CloudException`,
whose `Kind` says why. An answer is a `JsonNode` of `System.Text.Json`.

`CloudServer` is a cloud for as long as a program runs, to try it or to test with:

```csharp
using Qrace.Cloud;

var config = """
    server.url = "http://127.0.0.1:8012"
    database.url = "sqlite://cloud.db"
    accounts.admins = ["ada@example.com"]
    """;

using var server = new CloudServer(config);
var token = CloudServer.CreateToken(config, "ada@example.com", isForEverything: true);
using var cloud = new Cloud(server.Url, token);
Console.WriteLine(cloud.Call("get_me"));
```

One that is to stay is run by the program `qrace cloud start`.
[Its configuration](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/docs/configuration.md) has all there is to set.

| Folder | What it is |
| --- | --- |
| `src/`, `examples/` | The package, written by hand over the low layer |
| `generated/` | The low layer, from qrace-control's wrapper generator. Do not edit it: `CONTRIBUTING.md` says how it is made |
| `runtimes/` | The library built for each system, by `scripts/build-library.sh` |

Build and test it with a Rust toolchain and the .NET 8 SDK:

```sh
scripts/test.sh
```
