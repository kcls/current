# Current

`Current` is an incident tracker for community libraries, built atop the
[Odo](https://github.com/kcls/odo) platform.

## Quick Install Guide for Developers

Requires a running [Odo platform](https://github.com/kcls/odo). Current
deploys into the same dev cluster, using the build, deploy, and database
scripts and data loaders from an Odo checkout on the same machine. Point
`$ODO_HOME` at that checkout (Current's own scripts fall back to an `odo`
checkout next to this one when it is unset):

```bash
# For example, if Odo is checked out next to Current:
ODO_HOME="$(cd .. && pwd)/odo"
```

### Create The Database

The simplest approach for development is to create a new database within
the existing PostgreSQL instance used by Odo. Log in to the database 
host and do something along the lines of:

```bash
sudo -u postgres psql
CREATE USER current WITH PASSWORD 'demo123';
CREATE DATABASE current OWNER current;
```

### Setup Current

```bash
git clone https://github.com/kcls/current
cd current

# Add the K8s secrets
kubectl apply -f ./k8s/services/current/secrets.yaml

# Point Current at its database URL.
# The database must reachable from the cluster and the host (for tooling).
# A LAN IP or DNS name.  Not `localhost`.
./scripts/manage-secrets.sh update-db-url

# Deploy Current SQL schema
$ODO_HOME/scripts/manage-database.sh status
$ODO_HOME/scripts/manage-database.sh deploy

# Deploy Current Demo Data
$ODO_HOME/scripts/manage-database.sh deploy-demo

# Build and deploy services to the cluster. Odo's scripts act on the
# service-map.yaml of the checkout you run them from.
$ODO_HOME/scripts/build-and-deploy-service.sh --all
```

### Install Current's Data in Odo

Current's permissions, roles, grants, notification templates and asset
directories go into odo's database through their own sqitch project,
`src/sqitch/odo-registration`. Deploy it once odo's schema is in place,
and before the test fixtures below, whose users hold Current's roles.
Run from this checkout, it connects to odo's database, not Current's.

```bash
$ODO_HOME/scripts/manage-database.sh deploy-registration
# also status-registration, verify-registration, revert-registration
```

While it is deployed, odo's `revert-all` and `reset-demo` refuse to run,
since it depends on odo's schema. To rebuild odo's database, run
`revert-registration` here first, then `deploy-registration` again
afterwards.

On a cluster, the `current-migrate` image does this itself after
Current's schema, when it is given `ODO_DATABASE_URL`.

### Setup Tests

These steps create test accounts with well-known passwords and are meant
for dev/demo servers only.


```bash
# Current's test users and their roles, in odo's database
# (tests/fixtures/odo-registration/; needs deploy-registration first)
$ODO_HOME/scripts/manage-database.sh deploy-test-registration

# Load Current's local test data
$ODO_HOME/scripts/manage-database.sh deploy-test

# Install e2e dependencies
cd tests/e2e
npm install
npx playwright install-deps
cd ../..

# Optional: Run tests
./scripts/run-tests.sh --all
```

### Access Incident Tracker UI

Navigate to http://DEV-HOST:30080/incident-tracker and log in with 
e2e.current.staff / test123!

