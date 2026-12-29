#!/usr/bin/env bash
# Runs the 30-connection tests against an EMPTY test database. It drops schema agentdb.
# usage: DATABASE_URL=postgres://acb:...@127.0.0.1:5433/acb_test db/tests/run.sh
set -euo pipefail
cd "$(dirname "$0")"
: "${DATABASE_URL:?set DATABASE_URL to a test database}"
P="psql $DATABASE_URL -v ON_ERROR_STOP=1 -q"
name=$($P -Atc 'select current_database()')
[[ "$name" == *test* ]] || { echo "refusing: database name must contain 'test', got $name"; exit 1; }
$P -c 'drop schema if exists agentdb cascade' 2>/dev/null
for m in ../migrations/*.up.sql; do (echo 'begin;'; cat "$m"; echo 'commit;') | $P -f - >/dev/null; done
$P -f seed.sql >/dev/null
bench(){ pgbench "$DATABASE_URL" -n -c 30 -j 3 "$@" 2>&1 | grep -E 'processed|failed|latency average'; }
echo "claim:";   bench -t 70  -f claim.sql
log=$(mktemp -d); echo "events:"; bench -t 350 -l --log-prefix="$log/ev" -f events.sql
cat "$log"/ev* | awk '{print $3/1000}' | sort -n | awk '{a[NR]=$1} END{printf "95%% of writes within %.1f ms\n", a[int(NR*.95)]}'
echo "chain:";   bench -t 7   -f chain.sql
echo "publish:"; bench -t 7   -f publish.sql
$P -At -f check.sql | tee "$log/out"
if grep -qE '(^|\|)f$' "$log/out"; then echo FAILED; exit 1; else echo "ALL PASSED"; fi
