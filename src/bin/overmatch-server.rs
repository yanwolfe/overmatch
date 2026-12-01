/// jemalloc on Linux, where it was measured: on the two-core host a preloaded jemalloc (Ubuntu's
/// 5.3.0, under every `malloc`) cut the junction tick by 1.06 ms (95 % -1.68 to -0.43) for 9.9 MB
/// more resident memory (MEASURED, `.agents/scratch/sched-batch-measure-2026-12-01.md`). Here the
/// crate's own build serves Rust's allocations. Other platforms are unmeasured and keep the system
/// allocator.
#[cfg(target_os = "linux")]
#[global_allocator]
static ALLOCATOR: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

fn main() {
    overmatch::run_server();
}
