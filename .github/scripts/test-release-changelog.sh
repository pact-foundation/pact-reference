#!/usr/bin/env bash
set -euo pipefail

root=$(git rev-parse --show-toplevel)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

mkdir -p "$tmp/project/pact_ffi/src"
cd "$tmp/project"
git init -q
git config user.name "Release test"
git config user.email "release-test@example.com"
cat > Cargo.toml <<'EOF'
[workspace]
members = ["pact_ffi"]
resolver = "2"
EOF
cat > pact_ffi/Cargo.toml <<'EOF'
[package]
name = "pact_ffi"
version = "0.1.0"
edition = "2021"
EOF
echo 'pub fn value() -> u32 { 0 }' > pact_ffi/src/lib.rs
cargo generate-lockfile --offline
git add .
git commit -qm 'initial release'
git tag pact_ffi-v0.1.0
git clone -q "$tmp/project" "$tmp/published"

echo 'pub fn other() -> u32 { 1 }' >> pact_ffi/src/lib.rs
git add pact_ffi/src/lib.rs
git commit -qm 'chore(pact_verifier): release v1.6.1'
echo 'pub fn another() -> u32 { 2 }' >> pact_ffi/src/lib.rs
git add pact_ffi/src/lib.rs
git commit -qm 'chore(deps): update pact_mock_server v2.2.7'

sed '/^\[\[package\]\]/,$d' "$root/rust/release-plz.toml" > "$tmp/release-plz.toml"
release-plz update -p pact_ffi \
  --manifest-path Cargo.toml \
  --registry-manifest-path "$tmp/published/Cargo.toml" \
  --config "$tmp/release-plz.toml" \
  --repo-url https://github.com/pact-foundation/pact-reference

notes=$("$root/.github/scripts/changelog-section.sh" pact_ffi/CHANGELOG.md 0.1.1)
grep -qF 'Release v1.6.1' <<< "$notes"
grep -qF 'Update pact_mock_server v2.2.7' <<< "$notes"

if "$root/.github/scripts/changelog-section.sh" pact_ffi/CHANGELOG.md 0.1.2 > /dev/null 2> "$tmp/error"; then
  echo "Missing changelog section was accepted" >&2
  exit 1
fi
grep -qF 'No changelog section for 0.1.2 in pact_ffi/CHANGELOG.md' "$tmp/error"
