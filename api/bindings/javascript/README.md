# qrace-cloud for JavaScript and TypeScript

The package of qrace-cloud for Node 22 or later. It asks a cloud for its devices, bookings, projects and jobs, and runs a
cloud of one's own. Circuits are sent with qrace's own package.

> Every release has this package: [Installing](https://qrace-org.github.io/qrace/latest/installing.html) says how to get it.

```js,ignore
import { Cloud } from '@qrace/cloud';

const cloud = new Cloud('https://cloud.example.com', 'qrace_...');

for (const device of (await cloud.call('list_devices')).data) {
  console.log(device.name, device.is_online ? 'is online' : 'is offline');
}

await cloud.call('create_booking', {
  name: 'loke',
  starts_at: '2027-02-01T09:00:00Z',
  ends_at: '2027-02-01T10:00:00Z',
});
await cloud.download('get_data', 'job.npz', { id: '5655b4b8-a589-4b8b-89eb-5204625c141a' });
```

Each operation has the name that
[the description of the API](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/openapi/openapi.json) has for it.
`listOperations()` lists them with what each takes. One that the cloud refuses throws a `CloudError`, whose `kind` says why.

`CloudServer` is a cloud for as long as a program runs, to try it or to test with:

```js
import { Cloud, CloudServer, createToken } from '@qrace/cloud';

const config = `
  server.url = "http://127.0.0.1:8012"
  database.url = "sqlite://cloud.db"
  accounts.admins = ["ada@example.com"]
`;

const server = await CloudServer.start(config);
const token = await createToken(config, 'ada@example.com', { isForEverything: true });
console.log(await new Cloud(server.url, token).call('get_me'));
await server.stop();
```

One that is to stay is run by `qrace cloud start`.
[Its configuration](https://github.com/qrace-org/qrace/blob/main/qrace-cloud/docs/configuration.md) has all there is to set.

| Folder | What it is |
| --- | --- |
| `src/`, `examples/` | The package, written by hand over the low layer |
| `generated/` | The low layer, from qrace-control's wrapper generator. Do not edit it: `CONTRIBUTING.md` says how it is made |
| `native/` | The addon built for each system, by `scripts/build-addon.sh` |

Build and test it with a Rust toolchain and Node:

```sh
scripts/test.sh
```
