# disk — what bounds the build caches on this machine

Each thing that makes files removes them when it ends, except the tank build's cache (5). The one tool the machine needs installed is
cargo-sweep (`cargo install cargo-sweep`), which the release cap runs.

1. **Profiles**: `Cargo.toml` `[profile.*]`.
2. **The release cap**: `scripts/bays/cap_target.py`, run by `scripts/bays/release`.
3. **Lane scratch**: a bay's `tmp/`, deleted by the same release (`scripts/bays/lib.sh`).
4. **Hosted runs**: `scripts/aws/harness.py`, STATE.
5. **The tank build's cache**: `~/.cache/overmatch/tank-build` (under `$XDG_CACHE_HOME` when set), one
   for all checkouts. Nothing bounds it, and a killed cut leaves its `.cutting-*` folder there, one
   level down. With no tank build running, delete it by hand: `rm -rf ~/.cache/overmatch/tank-build`.
   The next build cuts its chains again.

`warm-target.sh` warms a fresh worktree's `target/` from main's; its header says how.
