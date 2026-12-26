# Production

How the production instance runs, and the checklist of what the operator does by
hand: what needs an account, a key or a shell on the server. The rest is set up
in Coolify already. In this file `<servidor>` is the Coolify server that runs it
and `<domínio>` is its public domain; the real values are not in this repository.

## What runs

| What | Where |
|---|---|
| The app | Coolify app `rahvo-production`, from the image `ghcr.io/jacksonsieben/rahvo` (tag `main` until the first release, then `latest`), on `<servidor>`, at `https://<domínio>` |
| The database | Coolify database `rahvo-production-db`, Postgres 18, its own volume. Not the previews' database |
| Persistent folders | `/var/lib/rahvo/backups` (a volume: the encrypted backups); `/run/secrets` (the server's `/data/rahvo/secrets`: the keys) |
| Ingress | Cloudflare (proxied DNS) → port 443 of `<servidor>` → Coolify's Traefik → the app. Port 80 is closed |
| Sign-up | Closed (`RAHVO_SIGN_UP=closed`): only the first account, made with the setup code, and the ones it invites |
| The app's environment | `DATABASE_URL`, `RAHVO_SIGN_UP=closed`, `RAHVO_PUBLIC_URL=https://<domínio>`, `RUST_LOG=info`, `RAHVO_BACKUP_KEEP=2`; then the keys below |
| Email | Through the operator's SMTP provider, from `no-reply@<domínio>` (step 10): the code that confirms an account's email |

Coolify's health check calls `http://127.0.0.1:8080/health` inside the container.
Leave its host at `127.0.0.1`: the image's busybox resolves `localhost` to `::1`,
and the API listens on IPv4 only.

## TLS: why a Cloudflare origin certificate

Only 443 is open, and the DNS record is proxied by Cloudflare (orange cloud), with
Cloudflare redirecting HTTP to HTTPS. That rules out Let's Encrypt at the origin:

- **HTTP-01** needs port 80, which is closed.
- **TLS-ALPN-01** needs the challenge's TLS handshake to reach Traefik, but with
  the record proxied the handshake ends at Cloudflare.

So Traefik serves a **Cloudflare Origin Certificate** (valid up to 15 years, trusted
only by Cloudflare), and Cloudflare's SSL mode is **Full (strict)**: browser →
Cloudflare with Cloudflare's public certificate, Cloudflare → `<servidor>` with
the origin certificate, checked. Traefik still has a `letsencrypt` resolver with
TLS-ALPN-01, for a domain on this server that isn't proxied; with the origin
certificate as the default, nothing is requested for `<domínio>`.

## Checklist

Do these in order. ☐ marks a step only the operator can do.

### 1. Oracle Cloud: open 443 only

- ☐ In the VCN's security list (or the instance's NSG), add an ingress rule for
  **TCP 443**. Prefer one rule for each of
  [Cloudflare's IP ranges](https://www.cloudflare.com/ips/) over `0.0.0.0/0`:
  then only Cloudflare reaches the origin. Don't open 80.
- ☐ Oracle's Ubuntu images also filter in the host's iptables. Over SSH on
  `<servidor>`:

  ```sh
  sudo iptables -I INPUT -p tcp --dport 443 -m state --state NEW -j ACCEPT
  sudo netfilter-persistent save
  ```

### 2. Cloudflare: DNS, TLS and the origin certificate

- ☐ **DNS**: an `A` record `<domínio>` → `<servidor>`'s public address,
  **proxied**.
- ☐ **SSL/TLS › Overview**: *Full (strict)*.
- ☐ **SSL/TLS › Edge Certificates**: *Always Use HTTPS* on.
- ☐ **SSL/TLS › Origin Server › Create Certificate**: RSA or ECC, hostnames
  `<domínio>` (and `*.<domínio>` if wanted), PEM. Over SSH on `<servidor>`:

  ```sh
  sudo install -d -m 700 /data/coolify/proxy/certs
  sudo tee /data/coolify/proxy/certs/origin.pem >/dev/null   # paste the certificate, Ctrl-D
  sudo tee /data/coolify/proxy/certs/origin.key >/dev/null   # paste the private key, Ctrl-D
  sudo chmod 600 /data/coolify/proxy/certs/origin.key
  sudo tee /data/coolify/proxy/dynamic/cloudflare-origin.yml >/dev/null <<'EOF'
  tls:
    stores:
      default:
        defaultCertificate:
          certFile: /traefik/certs/origin.pem
          keyFile: /traefik/certs/origin.key
  EOF
  ```

  Traefik reads the dynamic folder as it changes: no restart. Check from your
  computer: `curl -sS https://<domínio>/health` answers with `"status":"ok"`.

### 3. The first account

- ☐ In Coolify, open `rahvo-production` › *Logs*: while there is no account, the
  log says *create the first one with this setup code: XXXX-XXXX*. Open
  `https://<domínio>`, enter the code, and make the account.
- Check that sign-up is closed:

  ```sh
  curl -sS -H 'Content-Type: application/json' \
    -d '{"name":"x","email":"x@example.com","password":"a long enough password"}' \
    https://<domínio>/api/sign-up
  # {"error":{"code":"sign_up_closed", ...}}   (HTTP 403)
  ```

  The scheduled task `check-sign-up-closed` (off; *Execute now*) does the same
  inside the container and prints `403 Forbidden`.

### 4. The keys on the server

Over SSH on `<servidor>`. The container runs as user 10001, so the files are
readable (644) inside a closed folder (700):

```sh
sudo install -d -m 700 -o 10001 -g 10001 /data/rahvo/secrets
cd /data/rahvo/secrets
sudo sh -c 'umask 022; openssl rand -base64 32 > master.key'
sudo install -m 644 -o 10001 -g 10001 <downloaded key>.pem enablebanking.pem
```

- ☐ **The master key**: made on the server, as above. It encrypts what opens the
  bank connections and the Trading 212 keys ([README](../README.md#connect-banks)).
- ☐ **The Enable Banking key**: the private key of the application (step 6).
- ☐ In Coolify, `rahvo-production` › *Environment Variables*, add, then
  *Redeploy*:

  | Variable | Value |
  |---|---|
  | `RAHVO_SECRET_KEY_FILE` | `/run/secrets/master.key` |
  | `RAHVO_ENABLEBANKING_KEY_FILE` | `/run/secrets/enablebanking.pem` |
  | `RAHVO_ENABLEBANKING_APP_ID` | the application's id |

  Add the three together: the API refuses to start with only some of the Enable
  Banking ones. With the master key alone, Trading 212 works and banks don't.
  The log then says whether Enable Banking knows the application.

### 5. Backups to Cloudflare R2

The backup is the README's ([Back up](../README.md#back-up)): `pg_dump`, encrypted
to a key pair whose private half never reaches the server. The image has it as
`rahvo-backup`; Coolify runs it every day in the app's container, it keeps the
newest `RAHVO_BACKUP_KEEP` backups in the `/var/lib/rahvo/backups` volume, and
Coolify copies that volume to R2.

- ☐ **The key pair**, on your own computer (not the server):

  ```sh
  (umask 077; docker run --rm ghcr.io/jacksonsieben/rahvo:main backup-keygen > rahvo-backup.key)
  grep -o 'rahvo-backup-public-1:.*' rahvo-backup.key
  ```

  In Coolify, set `RAHVO_BACKUP_PUBLIC_KEY` on `rahvo-production` to the
  `rahvo-backup-public-1:…` line, and *Redeploy*. A public key is not a secret.
- ☐ **R2**: in Cloudflare, *R2 › Create bucket* (for example `rahvo-backups`),
  then *Manage API tokens › Create API token* with *Object Read & Write* on that
  bucket only. In Coolify, *Storages › Add*: endpoint
  `https://<account id>.r2.cloudflarestorage.com`, region `auto`, the bucket,
  the token's access key and secret.
- ☐ In Coolify, `rahvo-production` › *Scheduled Tasks*: enable the task
  `backup` (`rahvo-backup`, daily at 03:17 UTC) and run it once (the
  `main` image has `rahvo-backup`; `latest` won't until the first release). Its output names the file it wrote.
- ☐ In `rahvo-production` › *Storages*, the volume `rahvo-backups`: turn on its
  backup to the R2 storage, daily, after the task (for example at 03:47 UTC).
- ☐ Once, a **restore drill** on your computer: download a backup from R2,
  decrypt it and list it.

  ```sh
  docker run --rm -i --user "$(id -u)" -v ./rahvo-backup.key:/backup.key:ro \
    ghcr.io/jacksonsieben/rahvo:main backup-decrypt /backup.key \
    < rahvo-<date>.backup > rahvo.dump
  docker run --rm -i postgres:18-alpine pg_restore --list < rahvo.dump | grep 'TABLE public users'
  rm rahvo.dump
  ```

### 6. Enable Banking

- ☐ In Enable Banking's control panel, register a **production** application
  with the redirect address `https://<domínio>/api/connections/callback`, and
  download its private key (step 4).
- ☐ Without a contract, the application only reaches accounts linked to it: open
  the application and **link each bank account** there. Then connect the same
  bank in Rahvo (*Accounts › Connect a bank*).

### 7. Trading 212

- ☐ In the Trading 212 app, make an API key for each account (Invest, Stocks
  ISA) with **read permissions only**: execute orders off. Paste it in Rahvo,
  *Accounts › Connect Trading 212*. It needs the master key (step 4), not Enable
  Banking.

### 8. Where the copies of the keys live

| Key | On the server | Copy |
|---|---|---|
| Master key (`master.key`) | `/data/rahvo/secrets` | the password manager, as a file or its text |
| Enable Banking key (`enablebanking.pem`) | `/data/rahvo/secrets` | the password manager (Enable Banking can't show it again) |
| Backup private key (`rahvo-backup.key`) | **never** | the password manager, and one offline copy (paper or a USB stick) |
| Cloudflare origin key | `/data/coolify/proxy/certs` | none needed: make a new one if lost |
| SMTP password (`smtp-password`) | `/data/rahvo/secrets` | none needed: make a new one at the provider if lost |
| Google client secret (`google-client-secret`) | `/data/rahvo/secrets` | none needed: make a new one in Google Cloud if lost |
| R2 token, Coolify API token | in Coolify, in GitHub | none needed: make new ones if lost |

Keep them away from the backups of the database and away from R2: a backup
together with the master key opens the bank connections, and the backup private
key opens every backup. Without the master key no bank or Trading 212
connection opens (connect them again: [README](../README.md#connect-banks)). Without
the backup private key, no backup opens.

### 9. The release pipeline

The weekly Release PR and the deploy need four **repository secrets** (*Settings
› Secrets and variables › Actions*), which only the operator can create:

| Secret | What |
|---|---|
| ☐ `RELEASE_APP_ID` | the Release App's ID ([releases](releases.md#the-release-app)) |
| ☐ `RELEASE_APP_PRIVATE_KEY` | the Release App's private key, the whole `.pem` |
| ☐ `DEPLOY_WEBHOOK_URL` | `rahvo-production` › *Webhooks* › *Deploy Webhook* in Coolify |
| ☐ `DEPLOY_WEBHOOK_TOKEN` | a Coolify API token with the *deploy* permission only |

Coolify's API must be reachable from GitHub's runners at that URL.

Then the first release:

1. ☐ *Actions › Release PR › Run workflow* (or wait for Monday). It opens the
   Release PR `Release 0.1.0`.
2. ☐ Merge it. The tag `v0.1.0` starts *Release*: build, smoke test, push
   `0.1.0`, `0.1` and `latest`, the deploy webhook, the GitHub Release.
3. ☐ In Coolify, set `rahvo-production`'s image tag from `main` to `latest` (and use
   `:latest` in the backup commands above from then on), and
   *Redeploy*. From then on each release deploys itself.
4. Check: `curl -sS https://<domínio>/health` answers with the version it runs.

### 10. Email

Rahvo sends one email: the 6-digit code that confirms an account's address
([README](../README.md#email)). Until this step is done nothing changes: no
account is asked to confirm, and sign-up can't open. Once it is done, every
account, the admin's included, is asked for the code at its next visit, and
until it types it the API answers `email_unconfirmed` to everything else.

- ☐ **The provider.** Pick an SMTP provider that sends from your own domain
  (any transactional one, or your email host's SMTP). Add `<domínio>` there as a
  sending domain; the sender is `no-reply@<domínio>`. Nothing needs to receive
  mail at that address.
- ☐ **DNS**, in Cloudflare, with the exact values the provider shows. These
  records are *DNS only* (grey cloud):

  | Record | Name | Value |
  |---|---|---|
  | SPF | `<domínio>`, or the provider's own subdomain (the *return path*) | `TXT`, `v=spf1 include:<the provider's> ~all`. One SPF record per name: if one exists, add the `include:` to it |
  | DKIM | `<selector>._domainkey.<domínio>`, as the provider names it | the `TXT` or `CNAME` it gives |
  | DMARC | `_dmarc.<domínio>` | `TXT`, `v=DMARC1; p=none; rua=mailto:<an address of yours>`. Once its reports show SPF and DKIM passing, raise `p=none` to `p=quarantine` |

  Wait until the provider shows the domain as verified.
- ☐ **The SMTP credentials**: make them at the provider, allowed to send only if
  it can. The password goes beside the keys of step 4, over SSH on `<servidor>`:

  ```sh
  sudo sh -c 'umask 022; cat > /data/rahvo/secrets/smtp-password'   # paste, then Ctrl-D
  sudo chown 10001:10001 /data/rahvo/secrets/smtp-password
  ```

- ☐ In Coolify, `rahvo-production` › *Environment Variables*, add, then
  *Redeploy*:

  | Variable | Value |
  |---|---|
  | `RAHVO_SMTP_HOST` | the provider's SMTP host |
  | `RAHVO_SMTP_PORT` | `587` (then leave `RAHVO_SMTP_SECURITY` out: STARTTLS), or `465` (TLS) |
  | `RAHVO_SMTP_USERNAME` | the SMTP user |
  | `RAHVO_SMTP_PASSWORD_FILE` | `/run/secrets/smtp-password` |
  | `RAHVO_SMTP_FROM` | `Rahvo <no-reply@<domínio>>` |
  | `RAHVO_SMTP_REPLY_TO` | optional: an address that reads replies |

- ☐ **Check.** The log says *email goes through `<host>:587` from Rahvo
  <no-reply@…>*, and no warning *the SMTP server can't be used yet* follows.
  Open `https://<domínio>`: Rahvo asks for the code it sent to the admin's
  address. The email arrives in the inbox, not in spam, and its headers
  (*Show original*) say `spf=pass`, `dkim=pass` and `dmarc=pass`.
- Sign-up stays closed (`RAHVO_SIGN_UP=closed`): email makes opening it possible,
  it doesn't open it.

### 11. Sign in with Google

Only Google is on; GitHub and OpenID Connect stay off (their variables unset).
How providers work: [README](../README.md#sign-in-with-a-provider).

- ☐ **The client**, in [Google Cloud](https://console.cloud.google.com) ›
  *APIs & Services*: the *OAuth consent screen* (type *External*, app name
  Rahvo, the scopes `openid`, `email` and `profile`, privacy and terms pages
  `https://<domínio>/privacy` and `https://<domínio>/terms`), published *In
  production*; then *Credentials* › *Create credentials* › *OAuth client ID*,
  type *Web application*, with the authorised redirect URI

  ```
  https://<domínio>/api/oauth/google/callback
  ```

- ☐ **The secret** goes beside the keys of step 4, over SSH on `<servidor>`:

  ```sh
  sudo sh -c 'umask 022; cat > /data/rahvo/secrets/google-client-secret'   # paste, then Ctrl-D
  sudo chown 10001:10001 /data/rahvo/secrets/google-client-secret
  ```

- ☐ In Coolify, `rahvo-production` › *Environment Variables*, add, then
  *Redeploy*:

  | Variable | Value |
  |---|---|
  | `RAHVO_GOOGLE_CLIENT_ID` | the client id (`….apps.googleusercontent.com`) |
  | `RAHVO_GOOGLE_CLIENT_SECRET_FILE` | `/run/secrets/google-client-secret` |

  `RAHVO_PUBLIC_URL` must be `https://<domínio>` (step "What runs"): the
  redirect address is made from it and must match Google's exactly.
- ☐ **Check.** `curl -s https://<domínio>/api/setup` lists `google` in
  `providers`. Signed out, `https://<domínio>/sign-in` shows *Continue with
  Google*; with the Google account whose email is the admin's, it opens Rahvo.
  A Google account with an email no Rahvo account has is sent back to sign-in
  with an error, and no account is created.
