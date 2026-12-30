# Contributing to qrace-cloud

It is a part of qrace: read [its page](../CONTRIBUTING.md) first. This one has what differs here. How the parts fit is in
[the design](./docs/design.md).

## Checks

```shell
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
scripts/test-postgres.sh
```

The tests run on SQLite. The last command runs them again on PostgreSQL, in a container.

`openapi/openapi.json` describes the API. A test fails when it is out of date; write it again with:

```shell
QRACE_UPDATE_OPENAPI=1 cargo test -p qrace-cloud --test api openapi
```

When the C interface changes, write its header, and then the low layers of the wrappers:

```shell
QRACE_CLOUD_UPDATE_HEADER=1 cargo test -p qrace-cloud-ffi --test header
QRACE_CLOUD_UPDATE_BINDINGS=1 cargo test -p qrace-cloud-ffi --test bindings
```

## The database

- A change to the tables is a new file in `crates/libs/db/migrations`. One that has been released is never changed.
- The same statements run on both databases, so a column is `TEXT`, `BIGINT` or `DOUBLE PRECISION`. A time is a `BIGINT` of
  milliseconds since 1970, and yes or no a `BIGINT` of 1 or 0.
- What reads and then writes does so in one transaction of `Db::begin`.

## The API

- Everything is below `/api/v1`. What is there may gain fields and routes, and loses none: what breaks a program goes to `v2`.
- An error is `{"detail": "..."}`, with the status that fits.
