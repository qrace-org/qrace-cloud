# qrace-cloud for R

It asks a cloud for its devices, bookings, projects and jobs, and runs a cloud of one's own, in R 4.3 or later. Circuits are
sent with the package `qrace` itself.

> Every release has this package: [Installing](https://qrace-org.github.io/qrace/latest/installing.html) says how to get it.

```r
library(qrace.cloud)

cloud <- cloud_connect("https://cloud.example.com", token = "qrace_...")

for (device in cloud_call(cloud, "list_devices")$data) {
  cat(device$name, "is", if (device$is_online) "online" else "offline", "\n")
}

cloud_call(
  cloud, "create_booking",
  name = "loke", starts_at = "2027-02-01T09:00:00Z", ends_at = "2027-02-01T10:00:00Z"
)
cloud_download(cloud, "get_data", "job.npz", id = "5655b4b8-a589-4b8b-89eb-5204625c141a")
```

Each operation has the name that [the description of the API](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/openapi/openapi.json)
has for it. `list_operations()` lists them with what each takes. One that the cloud refuses is an error of the class
`cloud_error`, whose `kind` says why.

`server_start` gives a cloud for as long as a program runs, to try it or to test with:

```r
library(qrace.cloud)

config <- '
server.url = "http://127.0.0.1:8012"
database.url = "sqlite://cloud.db"
accounts.admins = ["ada@example.com"]
'

server <- server_start(config)
token <- create_token(config, "ada@example.com", is_for_everything = TRUE)
str(cloud_call(cloud_connect(server$url, token), "get_me"))
close(server)
```

One that is to stay is run by the program `qrace cloud start`.
[Its configuration](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/docs/configuration.md) has all there is to set.

| Folder | What it is |
| --- | --- |
| `R/`, `man/`, `examples/` | The package, written by hand over the low layer, its manual and an example |
| `src/` | How the low layer is built and installed |
| `generated/` | The low layer, from qrace-control's wrapper generator. Do not edit it: `CONTRIBUTING.md` says how it is made |
| `native/` | The library built for each system, by `scripts/build-library.sh` |

Build and test it on Linux, with a Rust toolchain, R and a C compiler:

```sh
scripts/build-package.sh
scripts/test.sh
```
