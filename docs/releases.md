# Releases

Rahvo has versions and tags, so you know what is deployed, what changed
between two versions and where each image comes from. A release is cut by a
pull request that a workflow keeps ready; merging it is the release. It works
as Luotsi's does.

## Versions

[Semantic versioning](https://semver.org), with `0.x` until v1:

- **`0.MINOR`** (`0.1.4` → `0.2.0`) when the release brings a migration
  (`migrations/`) or a change to the API's types (`crates/api-types/src/`).
- **`0.x.PATCH`** (`0.1.4` → `0.1.5`) for everything else: fixes, new
  screens, docs, CI.

That is what the Release PR picks by itself, from the paths changed since the
last tag. A manual run can ask for `patch`, `minor` or `major` instead. The
first release, with no tag yet, is the code's version: `0.1.0`.

### One version, in every file

The version is written in each file that has one: `crates/api/`,
`crates/domain/`, `crates/api-types/` and `app/src-tauri/` `Cargo.toml`,
`app/package.json`, `app/src-tauri/tauri.conf.json`, and the lock files that
repeat them (`Cargo.lock`, `app/src-tauri/Cargo.lock`, `app/package-lock.json`).
[`.github/scripts/version.sh`](../.github/scripts/version.sh) reads and writes
them all:

```sh
.github/scripts/version.sh            # 0.1.0, or fails naming the files that differ
.github/scripts/version.sh check v0.1.0
.github/scripts/version.sh set 0.2.0  # every file
.github/scripts/version.sh next       # the next release's version (auto, patch, minor, major)
```

CI's *Release scripts* job runs `version.sh check` and the scripts' tests
(`.github/scripts/release.test.sh`) on every pull request. A tag that isn't
the code's version fails the release.

Pull requests don't change the version: the Release PR does.

## Changelog

[`CHANGELOG.md`](../CHANGELOG.md) follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). It is made at
release time, never by the pull requests themselves: with several agents
working at once, every PR would conflict on it (so there is no `Unreleased`
section). [`.github/scripts/changelog.sh`](../.github/scripts/changelog.sh)
lists every PR merged on `main` since the last tag, by its **title**, under
`## [<version>] - <date>`, grouped by type, the first that matches:

| Type | When |
|---|---|
| Dependencies | labeled `dependencies`, or opened by Dependabot |
| Security | the PR, or an issue it closes, is labeled `security` |
| Fixed | the PR, or an issue it closes, is labeled `bug` |
| Design | the title starts with `Design:` |
| Docs | the title starts with `Docs:` |
| CI and releases | the title starts with `CI:`, `Release:` or `Deploy:` |
| Added | the PR, or an issue it closes, is labeled `enhancement` or `feature` |
| Changed | everything else |

They are listed as Added, Changed, Fixed, Security, then Design, Docs, CI and
releases, Dependencies. Each version links, at the bottom of the file, to what
changed since the previous tag. So a PR's title says what changed for someone
who uses Rahvo (`Month: the cascade`). To see what the next release would list:

```sh
GITHUB_REPOSITORY=jacksonsieben/rahvo .github/scripts/changelog.sh section 0.2.0
```

## How a release happens

1. **The Release PR.** Every Monday at 06:17 UTC, and whenever you ask for one
   (*Actions › Release PR › Run workflow*), the
   [Release PR workflow](../.github/workflows/release-pr.yml) looks at `main`.
   With no commit since the last tag, it does nothing. Otherwise it writes the
   next version in every file and its section of `CHANGELOG.md`, and opens (or
   updates) the pull request **Release v&lt;version&gt;** from the branch
   `release/next`. Each run makes that branch again from `main`, and while the
   Release PR is open every push to `main` runs it too, so the PR always has
   everything merged so far; don't push to it. Such a run keeps the PR's
   version when it is higher than the automatic one (a bump you asked for);
   with no Release PR open, a push to `main` opens none.
2. **Its checks.** The branch and the PR are pushed and opened by the
   [Release App](#the-release-app), so the PR's CI runs like any PR's, with
   nothing to approve.
3. **The merge is the release.** When you merge it, the workflow's `Tag` job
   sees a version without a tag on `main`, in a push that changed
   `CHANGELOG.md`, tags that commit `v<version>` and starts the
   [Release workflow](../.github/workflows/release.yml) on the tag. It tags
   with the workflow's own token, not the App's: a tag pushed with that token
   starts no workflow, so Release runs exactly once, the run `Tag` starts.
   (Pushed with the App's token, the tag would also start Release through its
   `push: tags` trigger: twice.)
4. **The Release workflow** checks that the tag is the code's version, builds
   the image, smoke-tests it ([`deploy/smoke-test.sh`](../deploy/smoke-test.sh):
   the image next to a throwaway Postgres, its health, the app's page and a
   JSON error) and pushes it ([below](#the-image)). Then, in parallel:
   - it calls the [deploy webhook](#deploying-a-release);
   - it publishes the **GitHub Release** of the tag, with the version's
     section of `CHANGELOG.md` as its notes (the latest release, or a
     pre-release for a version such as `0.3.0-rc.1`).

   If a step fails, fix it and run *Release* again on the tag (*Run workflow*,
   *Use workflow from* › *Tags* › `v<version>`).

A tag pushed by hand (`git tag v0.2.0 && git push origin v0.2.0`, after the
version was merged) runs the same Release workflow. If `CHANGELOG.md` has no
section for it, its notes are made from the PRs since the previous tag.

A manual run of *Release* on a branch only builds and smoke-tests the image:
no push, no deploy, no release.

## The Release App

What the workflow's own token (`github.token`) pushes or opens starts no
workflow, and a PR it opens has its checks held for approval. So the Release
PR workflow pushes `release/next` and opens or edits the PR with a token of a
GitHub App made for it, and the PR's checks run on their own.

Once, to set it up (an App already made for Luotsi can be installed on this
repository instead, with its secrets added here):

1. Create a GitHub App (*Settings › Developer settings › GitHub Apps › New
   GitHub App*), with no webhook and these **repository permissions** only:
   - **Contents**: read and write (push `release/next`, read the tags);
   - **Pull requests**: read and write (open and edit the Release PR, list the
     PRs for the changelog);
   - **Workflows**: read and write: `release/next` is made again from `main`
     each time, and GitHub refuses an App's push that brings changes to
     `.github/workflows/` without it;
   - Metadata: read (always on).
2. Install it on **this repository**.
3. Generate a private key, and add two **repository secrets** (*Settings ›
   Secrets and variables › Actions*):
   - `RELEASE_APP_ID`: the App's ID;
   - `RELEASE_APP_PRIVATE_KEY`: the private key (the whole `.pem` file).

Without them the workflow fails with an error that names the missing secrets;
it never falls back to `github.token`.

## The image

Each release pushes the image (the Dockerfile's last stage, linux/amd64) to
the GitHub Container Registry:

```
ghcr.io/jacksonsieben/rahvo:0.2.3     the version
ghcr.io/jacksonsieben/rahvo:0.2       the newest 0.2.x
ghcr.io/jacksonsieben/rahvo:latest    the newest release (not a pre-release such as 0.3.0-rc.1)
```

`main` gets `main` and `sha-<commit>` from the
[Image workflow](../.github/workflows/image.yml), and the previews their
`preview*` tags; `latest` is only ever a release.

The package is **public**: a server pulls it without a registry login.

```sh
docker pull ghcr.io/jacksonsieben/rahvo:latest
```

GitHub sets a package's visibility on its page only, not from a workflow:
once, open *Packages › rahvo › Package settings › Change visibility* and make
it public. The Release workflow checks it with an anonymous pull after each
push, and warns (it doesn't fail) while it isn't.

### Deploying a release

The server runs the image through Coolify, set to pull
`ghcr.io/jacksonsieben/rahvo:latest` (or `:0.2` to stay on a minor). With two
**repository secrets**, which the operator creates:

- `DEPLOY_WEBHOOK_URL`: the app's deploy webhook in Coolify (*the app ›
  Webhooks › Deploy Webhook*, of the form
  `https://<coolify-domain>/api/v1/deploy?uuid=<uuid>&force=false`);
- `DEPLOY_WEBHOOK_TOKEN`: a Coolify API token with the *deploy* permission
  (*Keys & Tokens › API tokens*), sent as `Authorization: Bearer …`;

the Release workflow calls the webhook once the image's tags are pushed, and
Coolify pulls the new `latest` and restarts the app. Without
`DEPLOY_WEBHOOK_URL` it says *not deployed* in its summary. The previews of
pull requests are not affected: they still use each PR's own preview image.

The production instance and its setup: [production](production.md).
