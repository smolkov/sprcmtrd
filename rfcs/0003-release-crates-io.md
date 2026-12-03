# Publish on crates.io from the release workflow

- RFC: 0003
- Status: done
- Spec: none (release process: `agent.md` "Releases", README "Releasing",
  `docs/src/development.md`)

## Summary

The GitHub release workflow also publishes the crate on crates.io, with a
short-lived token from crates.io Trusted Publishing instead of a stored API
token. The `verify` job gets the checks that would have caught the problems
of the 1.1.0 release: a yanked dependency in `Cargo.lock`, a package that
doesn't build, a tag that isn't on `main`.

## Motivation

1.1.0 was published by hand from a developer machine with a long-lived
crates.io token in `~/.cargo/credentials`. That is one more manual step to
forget, the crate isn't tied to the commit GitHub built, and the token is a
secret that can leak. The published `Cargo.lock` also pins
`pin-project-lite` 0.2.17, which is yanked: `cargo publish` only warned, and
no check failed.

## Scope

In: `.github/workflows/release.yml`, `deny.toml`, `Cargo.lock`
(`pin-project-lite`), the release docs (`agent.md`, README,
`docs/src/development.md`).
Out: GitLab (it builds its own binaries and has no crates.io step), the
`comtrade` crate split (`tasks/comtrade-crate.md`: once it exists, it is
published first, then `sprcmtrd`), release notes beyond `--generate-notes`.

## Guide-level explanation

A release stays: bump, commit, merge, push the tag, approve the deployment.
After the approval the workflow creates the GitHub release and then
publishes the same commit on crates.io. Nothing to do on the machine, no
token. A tag that isn't on `main`, a yanked dependency or a package that
doesn't build stop the run in `verify`, before anything is built.

One-time setup on crates.io (by the crate owner): sprcmtrd → Settings →
Trusted Publishing → add GitHub, repository `smolkov/sprcmtrd`, workflow
`release.yml`, environment `release`. Then the old API token can be revoked.

## Reference-level explanation

`verify` job, after the tag check:

- The tag's commit is on `main`: checkout with `fetch-depth: 0`, then
  `git merge-base --is-ancestor "$GITHUB_SHA" origin/main`. **(proposal)**
- `cargo publish --dry-run --locked`: packages and builds the crate as
  crates.io will.
- `cargo deny --locked check advisories bans sources` (cargo-deny at a
  fixed version through `taiki-e/install-action`), with `yanked = "deny"`
  in `deny.toml`: a yanked crate in `Cargo.lock` fails the release, and
  every pull request that touches `Cargo.lock` (`deny.yml`). **(proposal)**

New job `crates-io`, after `release`:

```yaml
crates-io:
  name: Publish on crates.io
  needs: release
  runs-on: ubuntu-latest
  environment: release          # the same approval; no second click
  permissions:
    contents: read
    id-token: write             # OIDC token for Trusted Publishing
  steps:
    - uses: actions/checkout@<sha> # v4.4.0
    - uses: dtolnay/rust-toolchain@<sha> # master, stable
    - uses: rust-lang/crates-io-auth-action@3268eb413133e2960fa4ae0e963ca76380c54cd9 # v1.0.6
      id: auth
    - run: cargo publish --locked
      env:
        CARGO_REGISTRY_TOKEN: ${{ steps.auth.outputs.token }}
```

- After the GitHub release, because a crates.io version can't be deleted
  (only yanked): if the build or the GitHub release fails, nothing is on
  crates.io. If publishing fails, the job can be re-run alone.
- Already published (a re-run after a timeout, or a version published by
  hand): `cargo info sprcmtrd@X.Y.Z --registry crates-io` finds it, and the
  job ends with a notice instead of an error. **(proposal)**
- The auth action revokes the token when the job ends.
- `dtolnay/rust-toolchain` and `actions/checkout` at the SHAs already used
  in the file; Dependabot keeps all three up to date.

`Cargo.lock`: `cargo update -p pin-project-lite` (0.2.17 → 0.2.19), so the
new `yanked = "deny"` passes.

Docs: `agent.md` step 3 and README / `docs/src/development.md` "Releasing"
say crates.io is part of the workflow, with the one-time setup; the manual
`cargo publish` stays as the fallback.

## Testing

- `cargo deny` locally with `yanked = "deny"`: fails with 0.2.17, passes with
  0.2.19.
- The workflow can't run before a real tag. `actionlint` on the file
  locally; the commands of the new `verify` steps run locally.
- First real run: the next release (1.1.1 with the lock fix, or the next
  feature release).

## Implementation plan

1. **No yanked crates**
   - Status: done (72acfd4)
   - Files: `deny.toml`, `Cargo.lock`
   - Result: `cargo deny` fails on a yanked crate; `pin-project-lite` 0.2.19
   - Tests: `cargo deny` before and after the update, all tests
2. **Release workflow**
   - Status: done (87fcca9)
   - Files: `.github/workflows/release.yml`
   - Result: `verify` checks `main`, packages and runs `cargo deny`; job
     `crates-io` publishes after the GitHub release
   - Tests: the `verify` commands locally; the YAML parsed and the job
     order checked. **(changed)** `actionlint` didn't run: downloading
     and running it was blocked in the agent's sandbox. Run it before the
     merge, or rely on the first release run.
3. **Docs**
   - Status: done
   - Files: `agent.md`, `README.md`, `docs/src/development.md`,
     `rfcs/readme.md`
   - Result: release steps with crates.io and the one-time setup; releases
     go through a `release-X.Y.Z` pull request. The duplicated
     "Releasing" and "GitLab" sections at the top of
     `docs/src/development.md` are removed.

## Decisions

Accepted with the proposals (2026-12-03):

1. Trusted Publishing; no stored crates.io token.
2. Publish after the GitHub release, under the same `release` approval.
3. `yanked = "deny"` in every `cargo deny` run.
4. No release yet; 1.1.1 is decided later.
