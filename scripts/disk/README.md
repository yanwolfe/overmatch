# disk — what bounds the build caches on this machine

Each thing that makes files removes them when it ends. The one tool the machine needs installed is
cargo-sweep (`cargo install cargo-sweep`), which the release cap runs.

1. **Profiles**: `Cargo.toml` `[profile.*]`.
2. **The release cap**: `scripts/bays/cap_target.py`, run by `scripts/bays/release`.
3. **Lane scratch**: a bay's `tmp/`, deleted by the same release (`scripts/bays/lib.sh`).
4. **Hosted runs**: `scripts/aws/harness.py`, STATE.

`warm-target.sh` warms a fresh worktree's `target/` from main's; its header says how.
