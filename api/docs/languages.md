# A cloud from your language

A program that runs circuits needs the package `qrace` only, with the cloud's address and a token: see
[Running on a backend](../../qrace-sdk/docs/src/running-on-a-backend.md). The packages here do all the rest that a cloud can be
asked, and [every release](../../docs/src/installing.md) has them.

| Language | Package | First program |
| --- | --- | --- |
| Python | `pip install "qrace[cloud]"`, `qrace.cloud` | [Its page](../bindings/python/README.md) |
| JavaScript and TypeScript | `@qrace/cloud` | [Its page](../bindings/javascript/README.md) |
| Java | `qrace.cloud` | [Its page](../bindings/java/README.md) |
| C# | `Qrace.Cloud` | [Its page](../bindings/csharp/README.md) |
| C++ | `qrace_cloud.hpp` | [Its page](../bindings/cpp/README.md) |
| Go | `go get github.com/qrace-org/qrace-go`, package `cloud` | [Its page](../bindings/go/README.md) |
| R | `qrace.cloud` | [Its page](../bindings/r/README.md) |
| Swift | `QraceCloud` | [Its page](../bindings/swift/README.md) |
| Dart | `qrace_cloud` | [Its page](../bindings/dart/README.md) |
| Ruby | `qrace/cloud` | [Its page](../bindings/ruby/README.md) |
| C | `qrace_cloud.h` | [An example](../crates/interface/c/examples/cloud.c) |
| Rust | `qrace::cloud`, a feature of the crate `qrace`, and `qrace-cloud` for a cloud of one's own | [An example](../crates/client/examples/share_time.rs) |

## The same in each

Each has two things, named as that language names things:

- **A `Cloud`** is a cloud at an address, asked with a token. `call` asks for an operation by its name and gives the answer, and
  `download` writes a file, such as all that a job measured. Several threads or tasks may use one.
- **A `CloudServer`** is a cloud of one's own, for as long as a program runs: to test against, or to try something. `create_token`
  makes a token for it, with no login.

There is one `call` for everything in place of a function for each thing. So a package can do all that the cloud can, and an
operation that is new in the cloud needs no new wrapper. Each operation has the name that
[the description of the API](../openapi/openapi.json) has for it, and the same arguments. `list_operations` lists them, and an
argument that an operation does not take is refused before anything is sent.

A failure says which kind it is: the input makes no sense, the token is not known, the user may not do it, there is no such
thing, it cannot be done as things are now, too much was asked, the cloud cannot be reached, or a file cannot be written.

## Without a package

The API is plain HTTP with JSON, and any language that speaks it will do:

```shell
curl --header "Authorization: Bearer $(cat ada.token)" https://cloud.example.com/api/v1/devices
```

`https://cloud.example.com/api/v1/openapi.json` describes all of it, for you and for programs that write clients.
