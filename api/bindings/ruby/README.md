# qrace-cloud for Ruby

It asks a cloud for its devices, bookings, projects and jobs, and runs a cloud of one's own, in Ruby 3.2 or later. Circuits
are sent with the gem `qrace` itself.

> Every release has this package: [Installing](https://qrace-org.github.io/qrace/latest/installing.html) says how to get it.

```ruby
require 'qrace/cloud'

cloud = Qrace::Cloud.new('https://cloud.example.com', token: 'qrace_...')

cloud.call('list_devices')['data'].each do |device|
  puts "#{device['name']} is #{device['is_online'] ? 'online' : 'offline'}"
end

cloud.call('create_booking', name: 'loke', starts_at: '2027-02-01T09:00:00Z', ends_at: '2027-02-01T10:00:00Z')
cloud.download('get_data', 'job.npz', id: '5655b4b8-a589-4b8b-89eb-5204625c141a')
```

Each operation has the name that [the description of the API](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/openapi/openapi.json)
has for it. `Qrace::Cloud.list_operations` lists them with what each takes. One that the cloud refuses raises a
`Qrace::Cloud::Error`, whose `kind` says why.

`Qrace::Cloud::Server` is a cloud for as long as a program runs, to try it or to test with:

```ruby
require 'qrace/cloud'

config = <<~TOML
  server.url = "http://127.0.0.1:8012"
  database.url = "sqlite://cloud.db"
  accounts.admins = ["ada@example.com"]
TOML

Qrace::Cloud::Server.start(config) do |server|
  token = Qrace::Cloud.create_token(config, 'ada@example.com', is_for_everything: true)
  p Qrace::Cloud.new(server.url, token: token).call('get_me')
end
```

One that is to stay is run by the program `qrace cloud start`.
[Its configuration](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/docs/configuration.md) has all there is to set.

| Folder | What it is |
| --- | --- |
| `lib/`, `examples/` | The gem, written by hand over the low layer |
| `generated/` | The low layer, from qrace-control's wrapper generator. Do not edit it: `CONTRIBUTING.md` says how it is made |
| `native/` | The library built for each system, by `scripts/build-library.sh` |

Build and test it with a Rust toolchain, Ruby and minitest:

```sh
scripts/build-package.sh
scripts/test.sh
```
