# Schema migration image: sqitch plus this release's core project, and
# what this release installs in odo's database (odo-registration).
#
# Published by release-build.yml under the same tag as the services, so a
# deployment repository can run the schema for exactly the release it is
# about to roll out (e.g. as an ArgoCD PreSync hook) and move both with one
# tag bump. demo-data is deliberately left out: an installation with its
# own data never deploys it.
#
#   docker run --rm -e DATABASE_URL=postgres://... \
#       [-e ODO_DATABASE_URL=postgres://...] <image> [sqitch deploy args]

FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends \
    sqitch \
    libdbd-pg-perl \
    postgresql-client \
    && rm -rf /var/lib/apt/lists/*

RUN useradd -m -u 1010 appuser

COPY src/sqitch/core/ /sqitch/
COPY src/sqitch/odo-registration/ /sqitch-odo/
COPY --chmod=0755 src/sqitch/migrate.sh /usr/local/bin/migrate

# sqitch records a committer on every change; there is no meaningful
# user in a container.
ENV SQITCH_FULLNAME="current migrate" \
    SQITCH_EMAIL="current-migrate@localhost"

USER appuser
WORKDIR /sqitch

ENTRYPOINT ["/usr/local/bin/migrate"]
