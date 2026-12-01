/// jemalloc on Linux, the platform it was measured on: on the two-core host a preloaded jemalloc
/// (Ubuntu's 5.3.0, replacing every `malloc`, C's included) cut the junction tick by 1.06 ms (95 %
/// -1.68 to -0.43) for 9.9 MB more resident memory (MEASURED,
/// `.agents/scratch/sched-batch-measure-2026-12-01.md`). This linked build serves Rust's
/// allocations only; its own gain is unmeasured until the host re-price. Other platforms keep the
/// system allocator.
#[cfg(target_os = "linux")]
#[global_allocator]
static ALLOCATOR: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

fn main() {
    overmatch::run_server();
}
