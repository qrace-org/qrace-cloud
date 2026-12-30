# Deployment

How to run a cloud on the internet: on Debian or Ubuntu, as a service behind a proxy that has the certificate. To try one on
your own computer, follow [the tutorial](getting-started.md) first.

## 1. Install

Every release has a package:

```shell
sudo apt install ./qrace-cloud_<version>_amd64.deb
```

It adds the program `qrace-cloud`, the service of that name and an account of its own for it, and starts nothing. On other
systems, `pip install "qrace[cloud]"` has the program, and how it is kept running is up to you.

## 2. Configure

Start from the example, and change it as [Configuration](configuration.md) says. The service may read the file, and nobody
else:

```shell
sudo install -m 0640 -g qrace-cloud /usr/share/qrace-cloud/cloud.toml /etc/qrace-cloud/cloud.toml
sudo nano /etc/qrace-cloud/cloud.toml
```

Take out what you do not use, such as `[mail]`, a login or a device: the example has one of each.

| Path | Holds |
| --- | --- |
| `/etc/qrace-cloud/` | `cloud.toml` and the devices' public keys, which the service cannot change |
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

With nginx, pass on WebSockets, which the backends open, and let large files through:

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

After that, [connect the devices](configuration.md#devices).

## Keep it

- **Back up** the folder `/var/lib/qrace-cloud`, and PostgreSQL if you use it. SQLite is copied while the cloud runs with
  `sudo -u qrace-cloud sqlite3 /var/lib/qrace-cloud/cloud.db ".backup '/var/lib/qrace-cloud/backup.db'"`. Without the private
  key, every laboratory has to be given a new public one.
- **Update** by installing the package of the next version. It changes the database when it starts, and an older version does
  not start with that database again, so back up first.
- **Its log** has people's addresses. The journal keeps it as long as `MaxRetentionSec` in `/etc/systemd/journald.conf` says.
- **A change of `cloud.toml`** counts after `sudo systemctl restart qrace-cloud`. Backends connect again by themselves.
  Jobs that they have go on meanwhile.
