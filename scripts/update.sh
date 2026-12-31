#!/usr/bin/env sh
set -eu

logs=target/update-logs
mkdir -p "$logs"

pids=""
trap 'kill $pids 2>/dev/null || true; exit 130' INT TERM

echo "Updating Rust"
rustup update

echo "Installing missing cargo tools"
cargo install cargo-edit cargo-update cargo-audit cargo-llvm-cov

echo "Updating GitHub Actions"
actions=$(sed -nE 's/^[[:space:]]*(-[[:space:]]+)?uses:[[:space:]]*([^[:space:]#]+@[^[:space:]#]+).*/\2/p' .github/workflows/*.yml | sort -u)
for action in $actions; do
  name=${action%@*}
  current=${action##*@}
  if ! printf '%s\n' "$current" | grep -Eq '^v?[0-9]+(\.[0-9]+)*$'; then
    echo "$action: skipped, not a version number"
    continue
  fi
  repository=$(printf '%s\n' "$name" | cut -d/ -f1,2)
  pattern=$(printf '%s\n' "$current" | sed -E 's/\./\\./g; s/[0-9]+/[0-9]+/g')
  tags=$(git ls-remote --tags --refs "https://github.com/$repository")
  latest=$(printf '%s\n' "$tags" | sed 's|.*refs/tags/||' | grep -E "^$pattern$" | sort -V | tail -n 1)
  if [ -z "$latest" ]; then
    echo "$action: no matching version found"
    exit 1
  fi
  if [ "$latest" = "$current" ]; then
    echo "$action: up to date"
  else
    OLD="$action" NEW="$name@$latest" perl -pi -e 's/(uses:\s*)\Q$ENV{OLD}\E(?=\s|$)/$1$ENV{NEW}/' .github/workflows/*.yml
    echo "$action: updated to $latest"
  fi
done

echo "Updating cargo tools and dependencies in parallel"
cargo install-update -a >"$logs/tools.log" 2>&1 &
tools_pid=$!
pids="$tools_pid"

dependencies_status=0
cargo upgrade --incompatible && cargo update || dependencies_status=$?

tools_status=0
wait "$tools_pid" || tools_status=$?
pids=""
echo "--- cargo tools"
cat "$logs/tools.log"

if [ "$dependencies_status" -ne 0 ] || [ "$tools_status" -ne 0 ]; then
  echo "Update failed"
  exit 1
fi

echo "Running checks and cargo audit in parallel"
cargo audit >"$logs/audit.log" 2>&1 &
audit_pid=$!
pids="$audit_pid"

check_status=0
scripts/check.sh || check_status=$?

audit_status=0
wait "$audit_pid" || audit_status=$?
echo "--- cargo audit"
cat "$logs/audit.log"

if [ "$check_status" -ne 0 ] || [ "$audit_status" -ne 0 ]; then
  echo "Checks or cargo audit failed"
  exit 1
fi
