# qrace-cloud for Java

It asks a cloud for its devices, bookings, projects and jobs, and runs a cloud of one's own, in Java 22 or later. Circuits
are sent with the package `qrace` itself.

> Every release has this package: [Installing](https://qrace-org.github.io/qrace/latest/installing.html) says how to get it.

```java
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import qrace.cloud.Cloud;

class AskCloud {
    public static void main(String[] args) {
        try (var cloud = new Cloud("https://cloud.example.com", "qrace_...")) {
            var devices = (Map<?, ?>) cloud.call("list_devices");
            for (var each : (List<?>) devices.get("data")) {
                var device = (Map<?, ?>) each;
                System.out.println(device.get("name") + (device.get("is_online").equals(true) ? " is online" : " is offline"));
            }

            cloud.call("create_booking", Map.of(
                "name", "loke", "starts_at", "2027-02-01T09:00:00Z", "ends_at", "2027-02-01T10:00:00Z"));
            cloud.download("get_data", Path.of("job.npz"), Map.of("id", "5655b4b8-a589-4b8b-89eb-5204625c141a"));
        }
    }
}
```

Each operation has the name that [the description of the API](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/openapi/openapi.json)
has for it. `Cloud.listOperations()` lists them with what each takes. One that the cloud refuses throws a `CloudException`,
whose `getKind()` says why.

`CloudServer` is a cloud for as long as a program runs, to try it or to test with:

```java
import qrace.cloud.Cloud;
import qrace.cloud.CloudServer;

class RunCloud {
    private static final String CONFIG = """
        server.url = "http://127.0.0.1:8012"
        database.url = "sqlite://cloud.db"
        accounts.admins = ["ada@example.com"]
        """;

    public static void main(String[] args) {
        try (var server = new CloudServer(CONFIG)) {
            String token = CloudServer.createToken(CONFIG, "ada@example.com", 30, true);
            try (var cloud = new Cloud(server.getUrl(), token)) {
                System.out.println(cloud.call("get_me"));
            }
        }
    }
}
```

Run a program with `--enable-native-access=ALL-UNNAMED`, as Java warns of a package that calls a library of C.

A cloud that is to stay is run by the program `qrace cloud start`.
[Its configuration](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/docs/configuration.md) has all there is to set.

| Folder | What it is |
| --- | --- |
| `src/`, `examples/` | The package, written by hand over the low layer |
| `generated/` | The low layer, from qrace-control's wrapper generator. Do not edit it: `CONTRIBUTING.md` says how it is made |
| `native/` | The library built for each system, by `scripts/build-library.sh` |
| `tests/` | A project of its own, which takes the package as a user does |

Build and test it with a Rust toolchain and a JDK:

```sh
scripts/test.sh
```
