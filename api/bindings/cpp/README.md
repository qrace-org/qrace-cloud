# qrace-cloud for C++

The C++ package of qrace-cloud, for C++17. It asks a cloud for its devices, bookings, projects and jobs, and runs a cloud
of one's own. Circuits are sent with [qrace's own package](../../../qrace-sdk/bindings/cpp/README.md).

> Every release has this package: [Installing](https://qrace-org.github.io/qrace/latest/installing.html) says how to get it.

```cpp,ignore
#include <iostream>

#include <qrace_cloud.hpp>

int main() {
    const qrace::cloud::Cloud cloud("https://cloud.example.com", "qrace_...");

    std::cout << cloud.call("list_devices") << "\n";

    cloud.call(
        "create_booking",
        R"({"name": "loke", "starts_at": "2027-02-01T09:00:00Z", "ends_at": "2027-02-01T10:00:00Z"})");
    cloud.download("get_data", "job.npz", R"({"id": "5655b4b8-a589-4b8b-89eb-5204625c141a"})");
}
```

Arguments and answers are the text of JSON, for the JSON library that your program has: C++ has none of its own.

Each operation has the name that [the description of the API](../../openapi/openapi.json) has for it. `list_operations()`
lists them with what each takes. One that the cloud refuses throws a `qrace::cloud::Error`, whose `kind()` says why.

`CloudServer` is a cloud for as long as a program runs, to try it or to test with:

```cpp
#include <iostream>
#include <string>

#include <qrace_cloud.hpp>

int main() {
    const std::string config = R"(
        server.url = "http://127.0.0.1:8012"
        database.url = "sqlite://cloud.db"
        accounts.admins = ["ada@example.com"]
    )";

    const qrace::cloud::CloudServer server(config);
    qrace::cloud::TokenOptions options;
    options.is_for_everything = true;
    const std::string token = qrace::cloud::create_token(config, "ada@example.com", options);
    std::cout << qrace::cloud::Cloud(server.url(), token).call("get_me") << "\n";
}
```

One that is to stay is run by `qrace cloud start`. [Its configuration](../../docs/configuration.md) has all there is to set.

| Folder | What it is |
| --- | --- |
| `include/` | The package, headers written by hand over the low layer |
| `generated/` | The low layer, from qrace-control's wrapper generator. Do not edit it: [CONTRIBUTING](../../CONTRIBUTING.md) says how it is made |
| `packages/` | The package put together with its library, by `scripts/build-package.sh` |

Build and test it with a Rust toolchain, a C++17 compiler and pkg-config:

```sh
scripts/build-package.sh
scripts/test.sh
```
