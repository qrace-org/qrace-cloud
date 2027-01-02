# Deployment

How to run a cloud on the internet: on Debian or Ubuntu, as a service behind a proxy that has the certificate. To try one on
your own computer, follow [the tutorial](../tutorial.md) first.

## 1. Install

Every release has a package, and a file `SHA256SUMS` to check it with:

```shell
sha256sum --check --ignore-missing SHA256SUMS
sudo apt install ./qrace-cloud_<version>_amd64.deb
```

It adds the program `qrace-cloud`, the web pages, the service `qrace-cloud`, an account of its own for it and a configuration,
and starts nothing. The archive for macOS has the same program and pages, [to try them](../runner/deployment.md#try-it-on-a-mac).

## 2. Configure

`/etc/qrace-cloud/cloud.toml` has every setting with what it does and its recommended value. The service may read it, and
nobody else:

```shell
sudo nano /etc/qrace-cloud/cloud.toml
```

Three things are yours to fill in: `server.url`, the address that people type, `accounts.admins`, and a way to sign in, one of
`[[logins]]`. [Configuration](configuration.md) says more of each. The file is never changed by an upgrade: what a later version
adds has its default until you set it, and `/usr/share/qrace-cloud/cloud.toml` shows how.

| Path | Holds |
| --- | --- |
| `/etc/qrace-cloud/` | `cloud.toml`, which the service cannot change |
| `/var/lib/qrace-cloud/` | the cloud's private key, the files of the jobs, and the database if it is SQLite |

**SQLite or PostgreSQL**: a file is enough for a laboratory and its guests. Take PostgreSQL if you run one already, or want
its backups while the cloud runs. Data does not move from one to the other, so choose before people sign in.

## 3. Put a proxy in front

The cloud listens on this machine only, and speaks HTTP. A proxy such as Caddy or nginx has the certificate and passes on
what comes. With Caddy, which gets the certificate itself, this is the whole `Caddyfile`:

```text
cloud.example.com {
    reverse_proxy 127.0.0.1:8012
}
```

With nginx, pass on WebSockets, which the runners open, and let large files through:

```text
location / {
    proxy_pass http://127.0.0.1:8012;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_set_header Upgrade $http_upgrade;
    proxy_set_header Connection $connection_upgrade;
    proxy_set_header X-Forwarded-For $remote_addr;
    proxy_buffering off;
    proxy_read_timeout 120s;
    client_max_body_size 33m;
}
```

Its `http` section needs `map $http_upgrade $connection_upgrade { default upgrade; '' close; }`.

Then name the proxy in the configuration, or all people count as one address and share its limit:

```toml
[server]
trusted_proxies = ["127.0.0.1"]
```

## 4. Start

```shell
sudo systemctl enable --now qrace-cloud
journalctl -u qrace-cloud -f
curl https://cloud.example.com/api/v1/health
```

Sign in with an email of `accounts.admins`, or make a token without a login:

```shell
sudo -u qrace-cloud qrace-cloud token you@example.com --everything --config /etc/qrace-cloud/cloud.toml
```

After that, [add the chips](configuration.md#devices).

## Keep it

- **Back up** the folder `/var/lib/qrace-cloud`, and PostgreSQL if you use it. SQLite is copied while the cloud runs with
  `sudo -u qrace-cloud sqlite3 /var/lib/qrace-cloud/cloud.db ".backup '/var/lib/qrace-cloud/backup.db'"`. Without the private
  key, every runner has to register again.
- **Update** by installing the package of the next version. It changes the database when it starts, and an older version does
  not start with that database again, so back up first. If its year or month is another, update the runners too: the log
  names those that differ.
- **Its log** has people's addresses. The journal keeps it as long as `MaxRetentionSec` in `/etc/systemd/journald.conf` says.
- **A change of `cloud.toml`** counts after `sudo systemctl restart qrace-cloud`. Runners connect again by themselves.
  Jobs that they have go on meanwhile.
