#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
candidate="$root/rust-api/target/rust-gateway-documents"
export FIXTURE_BIN="${FIXTURE_BIN:-$root/rust-api/target/debug/debug}" FIXTURE_ROOT="$root"
for executable in webtopup-rust-api document_gateway; do
  if [[ ! -x "$FIXTURE_BIN/$executable" ]]; then
    printf 'fixture executable missing: %s\n' "$FIXTURE_BIN/$executable" >&2
    exit 1
  fi
done
candidate="$root/rust-api/target/rust-gateway-documents"
test -f "$candidate/tools/postgres-migration/migrate.mjs"
tmp=$(mktemp -d); pg=; rd=
cleanup(){ for c in "$rd" "$pg"; do if [[ -n $c ]]; then docker rm -fv "$c" >/dev/null 2>&1 || true; fi; done; rm -rf "$tmp"; }; trap cleanup EXIT
pg=$(docker run -d -p 127.0.0.1::5432 -e POSTGRES_PASSWORD=fixture -e POSTGRES_DB=webtopup_ci_guest_list postgres:17.6)
rd=$(docker run -d -p 127.0.0.1::6379 redis:8.2.2)
wait_container(){
  local container="$1" probe="$2" label="$3"
  for _ in {1..60}; do
    if [[ "$(docker inspect -f '{{.State.Running}}' "$container" 2>/dev/null || true)" != true ]]; then
      docker logs "$container" >&2 2>/dev/null || true
      printf '%s container stopped before readiness\n' "$label" >&2
      return 1
    fi
    if docker exec "$container" sh -c "$probe" >/dev/null 2>&1; then return 0; fi
    sleep .5
  done
  docker logs "$container" >&2 2>/dev/null || true
  printf '%s container did not become ready in 30 seconds\n' "$label" >&2
  return 1
}
wait_container "$pg" 'pg_isready -q -h 127.0.0.1 -U postgres' PostgreSQL
wait_container "$rd" 'redis-cli ping | grep -qx PONG' Redis
export PGHOST=127.0.0.1 PGPORT="$(docker port "$pg" 5432/tcp | cut -d: -f2)" PGUSER=postgres PGPASSWORD=fixture PGDATABASE=webtopup_ci_guest_list MIGRATION_DATABASE=webtopup_ci_guest_list
mkdir -p "$tmp/tools/postgres-migration" "$tmp/server" "$tmp/uploads"; ln -s "$root/server/node_modules" "$tmp/server/node_modules"; cp "$candidate/tools/postgres-migration/migrate.mjs" "$tmp/tools/postgres-migration/"
cd "$tmp"
env -i PATH="$PATH" PGHOST="$PGHOST" PGPORT="$PGPORT" PGUSER="$PGUSER" PGPASSWORD="$PGPASSWORD" PGDATABASE="$PGDATABASE" MIGRATION_DATABASE="$PGDATABASE" node tools/postgres-migration/migrate.mjs --directory "$candidate/rust-api/migrations" >migrate.log || { tail migrate.log; exit 1; }
env -i PATH="$PATH" FIXTURE_BIN="$FIXTURE_BIN" FIXTURE_ROOT="$root" REDIS_URL="redis://$(docker port "$rd" 6379/tcp)/0" DATABASE_URL="postgres://postgres:fixture@127.0.0.1:$PGPORT/$PGDATABASE" REWARDS_SQL_AUTH_ONLY="${REWARDS_SQL_AUTH_ONLY:-}" node "$root/scripts/smoke/guest-list-parity.cjs"
