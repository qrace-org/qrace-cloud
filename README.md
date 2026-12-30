# qrace-ui

The web pages of [qrace-cloud](https://github.com/qrace-org/qrace), which puts many quantum chips behind one
interface. They use nothing but its public API, so you can write pages of your own in their place.

They began as the dashboard of [tergite-frontend](https://github.com/tergite/tergite-frontend), and move to `qrace-cloud` one
page at a time. Today you can sign in, look at the chips and their parameters, book a chip, see the time that your projects have
left, manage their members, ask for more time or a new project, decide on what others ask for, and make tokens for programs. The
pages that have not moved yet are in [`old/`](./old).

qrace-ui is installed apart from qrace, and works with **qrace 2027.1.0-rc.5**.

## Try it

You need Node 22.18 or later, and Python 3.10 or later. This builds the pages, and starts a cloud on your own computer with a
simulated chip behind it:

```shell
npm ci
npm run build

python3 -m venv .venv
. .venv/bin/activate
pip install "qrace[all]==$(cat openapi/qrace-version)"
npm run cloud
```

Open <http://127.0.0.1:8031> and sign in with any email; you are an administrator as `ada@example.com`. Ctrl+C stops it all
and deletes what it kept.

## Serve it from your own cloud

`npm run build` makes the folder `dist`. Name it in the cloud's `cloud.toml`, and start the cloud again:

```toml
[server]
pages = "/srv/qrace-ui/dist"
```

## More

- [Contributing](./CONTRIBUTING.md): how to change the pages and test them.
- [Design](./DESIGN.md): how the code is laid out, and why.
- [Changelog](./CHANGELOG.md) and [credits](./CREDITS.md).

Licensed under [Apache 2.0](./LICENSE).
