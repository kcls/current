# Current — guidance for Claude

Current is an incident tracker for community libraries, built on the Odo
platform (kcls/odo). It runs against **its own database** (the
`incidents` schema only) and reaches everything else — auth, org
structure, users, files, notifications — through the odo HTTP APIs. It
is the reference implementation for Odo applications.

## Developer Preferences

- Do not add 'Co-authored-by' metadata to commit messages.
- Author all git commits as the human user.
- Keep commit message bodies concise, limited to 2 paragraphs; no need to
  fully document features in commit messages.

## Layout

- `src/rust/current/` — the API service. `odo-client` and `odo-service`
  are **git dependencies** on the odo repo (see Gotchas for the pin
  dance). Handlers per domain (incidents, patrons, bans, review, reports,
  templates, sub_locations); SeaORM entities in `src/entity/`.
- `src/ui/incident-tracker/` — React/Vite SPA (served at
  `/incident-tracker`); vendors its own copy of the core UI lib under
  `src/core/`. The serving path is a runtime setting, not a build: the
  image builds with a placeholder base and `INCIDENT_TRACKER_BASE_PATH`
  (`/` for a host root) is applied at container start by
  `docker-entrypoint.d/40-base-path.sh`, which also renders the nginx
  config from `nginx.conf.template`.
- `src/sqitch/core/` — sqitch project: 001 incidents baseline
  (self-contained snapshot) + 002 reference seed (incident templates,
  categories, link types, age ranges, sub-locations, ban letters).
- `src/sqitch/odo-registration/` — sqitch project `current-odo`, deployed
  into **odo's** database: everything Current installs in the platform
  (permissions, incident-* roles, grants, notification templates, asset
  directories with their upload routing). It replaced the registration
  manifest odo-register applied, which could only create; changes here
  can update and remove too. Rules and the tables it may write: odo's
  `docs/tech-docs/writing-data-in-sql.md`. The `current-migrate` image
  deploys it after Current's schema when given `ODO_DATABASE_URL`; in dev,
  `manage-database.sh deploy-registration` (odo's script, which connects
  to odo's database for the `*-registration` commands; odo's `revert-all`
  and `reset-demo` refuse while it is deployed). Templates go in a
  `$templates$` JSON block (one object per template, with its `sample_data`) so
  `src/rust/current/tests/odo_registration_templates.rs` renders each
  one, the check odo-notify's API made on create. 001 inserts only what
  is missing, so it is a no-op where odo-register installed the rows.
- `tests/fixtures/` — e2e fixtures, split by where they land:
  `odo-registration/` (users with passwords + role assignments) goes to
  odo's database via `manage-database.sh deploy-test-registration`; the
  review-chain SQL goes to Current's own database via
  `manage-database.sh deploy-test`.
- `tests/integration/` (the `current_mod` suite), `tests/e2e/`
  (Playwright, `current` project), `tests/db/` (pgTAP).
- `k8s/` — each service directory owns its manifests: `current/` has
  the API routes + `current-jwt-auth` SecurityPolicy (routes.yaml),
  `ui-incident-tracker/` has the SPA's route. Path prefixes claimed:
  `/api/v1/current`, `/incident-tracker` (registry lives in the odo
  repo's README). HTTPRoutes live in the gateway's namespace
  (`default`); the workloads live in `odo-pub`.
- `openapi/current.json` — committed spec;
  `./scripts/generate-openapi.sh` regenerates it (`--dump-openapi` on the
  service binary, no database needed) and `--check` is the CI drift gate.

## Build / deploy / test (dev k3s cluster)

- `cargo check` from `src/rust/current/`.
- `$ODO_HOME/scripts/build-and-deploy-service.sh <name>` (`current`,
  `ui-incident-tracker`, or `--all`), run from this checkout: odo's
  build/deploy scripts act on the nearest `service-map.yaml`, so this
  repo keeps no copies of them. Wait ~20s after a deploy.
- The scripts here build on an odo checkout: `ODO_HOME`, else `odo/`
  next to this checkout (`scripts/lib/odo-home.sh`; that sibling layout
  is also what odo-deploy's site scripts use, without exporting
  ODO_HOME). `manage-database.sh` is a thin wrapper around odo's shared
  one; `manage-secrets.sh` and `run-tests.sh` source odo's `common.sh`.
  All read Current's database settings (secret) from the
  `database:` block in `service-map.yaml`. pgTAP tests run via
  `$ODO_HOME/scripts/run-db-tests.sh`. Keep the `manage-database.sh`
  wrapper: odo-deploy runs `./scripts/manage-database.sh` in this
  checkout.
- `./scripts/run-tests.sh --db --integration --e2e --unit` — DB
  connection resolves from the `current-api` secret's single
  `DATABASE_URL`; PG* env vars are overrides only.
- e2e locally: `cd tests/e2e && BASE_URL=http://localhost:30080 npm test`.
- UI checks: `npx tsc --noEmit` and `npx vitest run` must both be fully
  clean. The UIs need a recent Node (>= 20).
- CI's Rust jobs (`ci.yml`, `openapi-drift.yml`) run in the Dockerfile's
  build image (`rust:<ver>-bookworm`): a Rust bump changes all three.
- Releases: `.github/workflows/release-build.yml` publishes images to
  `ghcr.io/<owner>/<repo>/<service>` from `build/**` pushes (`:<short-sha>`)
  and `vX.Y.Z` tags (`:<short-sha>`, `:vX.Y.Z`, `:vX.Y`; a suffixed
  prerelease tag like `vX.Y.Z-rc1` publishes no `:vX.Y`). This repo
  publishes only — it holds no credential for, and never writes to, any
  deployment repository, and ships no release artifacts: deployment repos
  consume `k8s/` as a kustomize remote base pinned to the tag. Current
  versions independently of odo, so each release must state the odo range it
  works against. The scheme lives in odo:
  `docs/tech-docs/release-management.md`.
- Fresh install order: create the `current` role and an empty database it
  owns on the PostgreSQL server by hand (Current does not own the server
  and no script creates them) → `manage-database.sh deploy` →
  `manage-database.sh deploy-registration` (into odo's database) →
  `manage-database.sh deploy-test-registration` (test users, also odo's)
  → `manage-database.sh deploy-test`. All idempotent; re-running is
  always safe. (See the README for the full sequence.)

## Conventions that matter

- **Cross-database references are stable uuids, never odo integer ids.**
  Every column/field referencing odo-owned data (org units, users,
  files, email groups) is a uuid; labels/names are resolved through the
  odo APIs at runtime (batched lookups, best-effort decoration). The JWT
  `org_unit` claim is the working org unit's uuid. `template_code` is a
  natural key. Current's own tables keep integer primary keys.
- Tests never hard-code database ids: org units resolve by tree code
  (root `OLS`, branch-with-review-chain `MAIN`, no-chain branch `HILL`),
  users by pinned uuid (`e2e00000-…`). Current owns ALL of its test
  users — `…-0201` e2e.current.coord / `…-0202` e2e.current.manager / `…-0203`
  e2e.current.admin / `…-0204` e2e.current.staff / `…-0205` e2e.current.data
  (read-only), defined in
  `tests/fixtures/odo-registration/001_e2e_users.sql` — and grants
  nothing on the platform's `e2e.*` users, so the odo and current suites
  never interact.
- Anything Current needs installed in the platform goes in the
  odo-registration sqitch project, and only into the tables odo's
  `docs/tech-docs/writing-data-in-sql.md` opens to apps. The services
  still have no odo-database connection: only `current-migrate` gets
  `ODO_DATABASE_URL`, for that project. Test-user passwords
  (`test123!`) are set in that SQL fixture, which skips `user/create`'s
  8-character minimum; keep them at least that long anyway.
- Soft deletes only (`deleted_at`); a DB trigger blocks hard deletes.

## Gotchas

- **Git-dep pin**: `Cargo.toml` pins `odo-client`/`odo-service` to an odo
  **release tag**, so the lock records which odo release is in the binary and
  an incidental `cargo` run cannot drift it. To move: edit the tag in
  `Cargo.toml`, run `cargo update -p odo-client -p odo-service`, commit both.
  Both crates share one git source and always move together. A newer odo has
  to be released before it can be pinned — `branch = "main"` is what this used
  to do, and it silently shipped `v0.1.0` against a months-old odo.
- Docker/BuildKit can serve stale cargo caches (phantom old code in
  deployed binaries): `docker builder prune --force --filter
  type=exec.cachemount`, then rebuild.
- 1–2 random e2e failures per run can happen; rerun before treating a
  failure as a regression.
- After `kubectl apply` of a changed deployment, verify the change
  actually landed (`kubectl get deploy … -o yaml`) — a rolling update
  can leave an old pod serving while a new one crashloops, making stale
  config look healthy. Prefer expressing operational changes as git
  edits and handing `kubectl` commands to the user.
