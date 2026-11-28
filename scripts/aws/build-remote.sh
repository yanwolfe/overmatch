#!/bin/bash
# Run on the harness's builder machine by `scripts/aws/harness.py build`, as `ubuntu`, in its home
# beside `src.tar.gz` (the commit's tracked files and `server-assets.txt`, the server's asset
# allowlist): the dedicated server and the client built by the release's recipe
# (`.github/actions/build-server`, `release.yml` build-client), packed as the release packs them,
# into `out/` with `SHA256SUMS`. The last line of its output is what the operator's poll prints.
set -euo pipefail

# Thin LTO in one codegen unit peaks above this machine's memory beside the linker.
sudo fallocate -l 8G /swapfile
sudo chmod 600 /swapfile
sudo mkswap -q /swapfile
sudo swapon /swapfile

echo 'packages'
sudo apt-get -o DPkg::Lock::Timeout=300 update -q
sudo DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=300 install -y -q --no-install-recommends \
  build-essential cmake pkg-config curl ca-certificates \
  libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev libx11-dev

echo 'toolchain'
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none
# shellcheck disable=SC1091 # Written by rustup just above.
. "$HOME/.cargo/env"

mkdir src out
tar -xzf src.tar.gz -C src
cd src
# The pinned channel installs on first use (rust-toolchain.toml).
cargo --version

echo 'server build'
cargo build --release --locked --no-default-features --bin overmatch-server 2>&1 | tail -n 3
mkdir -p stage/overmatch-server
cp target/release/overmatch-server stage/overmatch-server/
while IFS= read -r path; do
  mkdir -p "stage/overmatch-server/$(dirname "$path")"
  cp "$path" "stage/overmatch-server/$path"
done <server-assets.txt
tar -C stage -czf ../out/overmatch-server.tar.gz overmatch-server

echo 'client build'
cargo build --release --locked --bin overmatch 2>&1 | tail -n 3
mkdir -p stage/overmatch
cp target/release/overmatch stage/overmatch/
cp -r assets stage/overmatch/assets
tar -C stage -czf ../out/overmatch-client.tar.gz overmatch

cd ../out
sha256sum overmatch-server.tar.gz overmatch-client.tar.gz >SHA256SUMS
echo 'done'
