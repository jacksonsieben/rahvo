#!/bin/sh
# rahvo-backup: one encrypted backup of the database, made inside the image, for a
# scheduler that runs commands in the container (Coolify's scheduled tasks, cron with
# `docker exec`). README, "Back up"; docs/production.md.
#
#   RAHVO_BACKUP_PUBLIC_KEY   Required. The backup public key (rahvo-backup-public-1:…)
#                             or a file holding it. The private key never comes here.
#   RAHVO_BACKUP_DIR          Where the backups go. Default /var/lib/rahvo/backups
#   RAHVO_BACKUP_KEEP         How many to keep there, newest first. Default 2
#   DATABASE_URL or DATABASE_URL_FILE, as for the server.
#
# The dump goes straight into the encryption: nothing readable touches the disk. A
# backup is written under a temporary name and renamed only once pg_dump and the
# encryption have both succeeded, so a file named rahvo-*.backup is always whole.
set -eu
set -o pipefail

key=${RAHVO_BACKUP_PUBLIC_KEY:?set RAHVO_BACKUP_PUBLIC_KEY to the backup public key (README, "Back up")}
dir=${RAHVO_BACKUP_DIR:-/var/lib/rahvo/backups}
keep=${RAHVO_BACKUP_KEEP:-2}
case $keep in '' | *[!0-9]* | 0) echo "RAHVO_BACKUP_KEEP must be a number from 1" >&2; exit 2 ;; esac

if [ -n "${DATABASE_URL_FILE:-}" ]; then
  url=$(cat "$DATABASE_URL_FILE")
else
  url=${DATABASE_URL:?set DATABASE_URL or DATABASE_URL_FILE}
fi

umask 077
mkdir -p "$dir"
name=rahvo-$(date -u +%Y%m%dT%H%M%SZ).backup
partial=$dir/.$name.partial
trap 'rm -f "$partial"' EXIT

pg_dump -Fc -d "$url" | rahvo-api backup-encrypt "$key" >"$partial"
mv "$partial" "$dir/$name"
echo "Backed up: $dir/$name ($(wc -c <"$dir/$name") bytes)"

# The newest $keep stay; the copies kept away from the server are the history.
ls -1 "$dir" | { grep -E '^rahvo-[0-9]{8}T[0-9]{6}Z\.backup$' || true; } | sort -r | tail -n +"$((keep + 1))" |
  while read -r old; do
    rm -f "$dir/$old"
    echo "Removed: $dir/$old"
  done
