#!/bin/sh
# Entrypoint for the migration image (src/sqitch/Dockerfile): deploy the
# core sqitch project to DATABASE_URL, then, when ODO_DATABASE_URL is set,
# the odo-registration project (what Current installs in the platform) to
# odo's database. Arguments go to the core deploy only.
#
# A non-zero exit is the whole point: run as a PreSync hook, it is what
# stops the new release's pods from being rolled out. sqitch deploy's
# default mode reverts everything this run deployed when a change fails,
# so a failure leaves the schema where it started. The two projects are
# separate deploys: a failed registration leaves the core changes this
# run deployed in place, and the next run picks up from there.

set -eu

: "${DATABASE_URL:?DATABASE_URL is not set}"

echo "Schema before:"
sqitch status --target "$DATABASE_URL" || true

sqitch deploy --target "$DATABASE_URL" "$@"

if [ -z "${ODO_DATABASE_URL:-}" ]; then
    echo "ODO_DATABASE_URL is not set: Current's registration in odo's database is left as it is."
    exit 0
fi

cd /sqitch-odo
echo "Registration in odo's database before:"
sqitch status --target "$ODO_DATABASE_URL" || true

exec sqitch deploy --target "$ODO_DATABASE_URL"
