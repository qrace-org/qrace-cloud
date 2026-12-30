# qrace-cloud for Dart

It asks a cloud for its devices, bookings, projects and jobs, and runs a cloud of one's own, in Dart 3.8 or later. Circuits
are sent with the package `qrace` itself.

> Every release has this package: [Installing](https://qrace-org.github.io/qrace/latest/installing.html) says how to get it.

```dart
import 'package:qrace_cloud/qrace_cloud.dart';

Future<void> main() async {
  final cloud = Cloud('https://cloud.example.com', token: 'qrace_...');

  final devices = await cloud.call('list_devices');
  for (final device in devices['data'] as List<dynamic>) {
    print('${device['name']} is ${device['is_online'] == true ? 'online' : 'offline'}');
  }

  await cloud.call('create_booking', {
    'name': 'loke',
    'starts_at': '2027-02-01T09:00:00Z',
    'ends_at': '2027-02-01T10:00:00Z',
  });
  await cloud.download('get_data', 'job.npz', {'id': '5655b4b8-a589-4b8b-89eb-5204625c141a'});
}
```

Each operation has the name that [the description of the API](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/openapi/openapi.json)
has for it. `Cloud.listOperations()` lists them with what each takes. One that the cloud refuses throws a `CloudException`,
whose `kind` says why.

`CloudServer` is a cloud for as long as a program runs, to try it or to test with:

```dart
import 'package:qrace_cloud/qrace_cloud.dart';

const config = '''
server.url = "http://127.0.0.1:8012"
database.url = "sqlite://cloud.db"
accounts.admins = ["ada@example.com"]
''';

Future<void> main() async {
  final server = await CloudServer.start(config);
  final token = await createToken(config, 'ada@example.com', isForEverything: true);
  print(await Cloud(server.url, token: token).call('get_me'));
  await server.stop();
}
```

One that is to stay is run by the program `qrace cloud start`.
[Its configuration](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/docs/configuration.md) has all there is to set.

| Folder | What it is |
| --- | --- |
| `lib/`, `example/` | The package, written by hand over the low layer |
| `generated/` | The low layer, from qrace-control's wrapper generator, which `lib/src/generated` links to. Do not edit it: `CONTRIBUTING.md` says how it is made |
| `lib/src/native/` | The library built for each system, by `scripts/build-library.sh` |

Build and test it with a Rust toolchain and Dart:

```sh
scripts/build-package.sh
scripts/test.sh
```
