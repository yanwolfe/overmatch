#!/bin/bash
# Run on the harness's builder machine by `scripts/aws/harness.py build`, as `ubuntu`, in its home
# beside `src.tar.gz` (the commit's tracked files and `server-assets.txt`, the server's asset
# allowlist): the dedicated server and the client built by the release's recipe
# (`.github/actions/build-server`, `release.yml` build-client), packed as the release packs them,
# into `out/` with `SHA256SUMS`. The last line of its output is what the operator's poll prints.
#
# `build-remote.sh profiled` builds the server for a sampling profiler instead (`harness.py drive
# --perf`): the `profiling` profile (release's code generation, symbols kept) with frame pointers,
# which `perf record -g` walks for its call chains, and line tables in place of full debug info,
# which name inlined frames at a fraction of the size. Split debug info is off, Linux's default, over
# the profile's packed (macOS's dSYM), which here would move the line tables to a `.dwp` file the
# archive does not carry (DERIVED from rustc's split-debuginfo documentation; packed was never
# built on Linux). The client is the release's either way.
set -euo pipefail

case "${1:-release}" in
  release) server_profile=(--release) server_dir=release ;;
  profiled)
    server_profile=(--profile profiling) server_dir=profiling
    export RUSTFLAGS='-C force-frame-pointers=yes' CARGO_PROFILE_PROFILING_DEBUG=line-tables-only \
      CARGO_PROFILE_PROFILING_SPLIT_DEBUGINFO=off
    ;;
  *) echo "build-remote.sh: unknown build '$1'" >&2; exit 2 ;;
esac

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
cargo build "${server_profile[@]}" --locked --no-default-features --bin overmatch-server 2>&1 | tail -n 3
unset RUSTFLAGS CARGO_PROFILE_PROFILING_DEBUG CARGO_PROFILE_PROFILING_SPLIT_DEBUGINFO
mkdir -p stage/overmatch-server
cp "target/$server_dir/overmatch-server" stage/overmatch-server/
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
