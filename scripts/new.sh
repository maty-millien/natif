#!/usr/bin/env sh
set -eu
export LC_ALL=C

repository=https://github.com/maty-millien/natif
owner=maty-millien
default_icon=crates/natif-cli/templates/icon.png
default_agents=examples/blank/AGENTS.md
files=https://raw.githubusercontent.com/maty-millien/natif/main
registry=https://crates.io/api/v1/crates/natif

fail() {
  echo "$1" >&2
  exit 1
}

published_version() {
  curl -fsS "$registry/owners" 2>/dev/null | grep -q "\"login\":\"$owner\"" || return 0
  curl -fsS "$registry" | sed -n 's/.*"max_stable_version":"\([0-9.]*\)".*/\1/p'
}

create_app() {
  [ "$#" -eq 1 ] || fail "Give one name for the app, like my-app"
  name=$1
  case $name in
    [!a-z]* | *[!a-z0-9-]* | "" | app | natif | test)
      fail "$name cannot be used: choose lowercase letters, digits and hyphens, like my-app"
      ;;
  esac
  [ ! -e "$name" ] || fail "$name already exists"

  icon=$(mktemp)
  agents=$(mktemp)
  case $0 in
    */new.sh | new.sh)
      root=$(cd "$(dirname "$0")/.." && pwd)
      natif="{ path = \"$root/crates/natif\" }"
      cp "$root/$default_icon" "$icon"
      cp "$root/$default_agents" "$agents"
      ;;
    *)
      version=$(published_version)
      if [ -n "$version" ]; then
        natif="\"$version\""
      else
        tags=$(git ls-remote --tags --refs "$repository") || fail "Could not read the versions of natif"
        tag=$(printf '%s\n' "$tags" | sed 's|.*refs/tags/||' | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | sort -V | tail -n 1)
        [ -n "$tag" ] || fail "No version of natif was found"
        natif="{ git = \"$repository\", tag = \"$tag\" }"
      fi
      curl -fsSL "$files/$default_icon" -o "$icon" || fail "Could not download the icon"
      curl -fsSL "$files/$default_agents" -o "$agents" || fail "Could not download AGENTS.md"
      ;;
  esac

  words=$(printf '%s' "$name" | tr '-' ' ')
  first=$(printf '%.1s' "$words" | tr 'a-z' 'A-Z')
  title=$first${words#?}
  id=$(printf '%s' "$name" | tr -d '-')

  mkdir -p "$name/src" "$name/assets"
  cat "$icon" >"$name/assets/icon.png"
  cat "$agents" >"$name/AGENTS.md"
  printf 'target/\n.env\n.env.*\n' >"$name/.gitignore"

  cat >"$name/Cargo.toml" <<EOF
[package]
name = "$name"
version = "1.0.0"
edition = "2024"

[lib]
name = "app"
crate-type = ["lib", "cdylib"]

[dependencies]
natif = $natif

[package.metadata.natif]
name = "$title"
id = "com.example.$id"
build = 1
icon = "assets/icon.png"

[workspace]
EOF

  cat >"$name/src/main.rs" <<'EOF'
fn main() {
    app::main()
}
EOF

  cat >"$name/src/lib.rs" <<'EOF'
use natif::*;

fn app() -> impl View {
    let count = state(0);
    screen("Counter").content((
        text(move || format!("{} taps", count.get())),
        button("Add", move || count.update(|n| *n += 1)),
    ))
}

natif::main!(app);

#[test]
fn counts_taps() {
    let app = natif::test::App::launch(app);
    app.tap("Add");
    app.expect("1 taps");
}
EOF

  echo "Created. Next: cd $name, then cargo run web"
}

create_app "$@"
