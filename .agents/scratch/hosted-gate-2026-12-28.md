# The hosted gate: where its 35 minutes go, and what cuts them (#583)

28 December 2026, work paused half way. M = MEASURED on hosted 4-thread machines, D = DERIVED. Goal: under 20 minutes with nothing weaker in it.

## Before (M, one green run, 34 min 47 s)

| Step | Time |
|---|---|
| Setup, LFS, packages, cache (it hits; no dependency is recompiled) | 1 min 04 s |
| The library, compiled only so that 62 tool tests can link it | 7 min 18 s |
| The test build | 10 min 46 s |
| 3,297 library tests | 15 min 13 s |
| The tool tests | 22 s |

Every slot is taken: jobs wait 2 to 10 minutes to start, and the last job, `check`, another 2 to 6. More jobs slow the other threads; less work does not.

## The cuts, each its own commit

| Cut | Number | State |
|---|---|---|
| The lock that ran whole-app tests one at a time goes | 15 min 13 s to 8 min 57 s, all 3,284 pass (M) | Branch `park/gate-lock`; not reviewed. With 4 test threads the test program holds 6.2 GB at most, the machine 7.5 (M). **Not known: with 10 threads, as on the Mac**, where the lock may have kept memory down |
| Tests built without thin-local LTO and line tables | Test build 544 to 383 s, peak 13.5 to 11.0 GB; running 537 to 599 s (M, our crate only) | **`edit` holds**, run `gate-c2`, one machine (M): test build 361 s and 11.0 GB, against 352 s and 11.0 GB with only our crate changed; running 552 s against 511; all 3,284 pass. So CI and the Mac can share one profile, with `CARGO_PROFILE_EDIT_DEBUG=0`. The dependencies build once more, 20 min cold, then come from the cache |
| The tool tests, and the library they link, move to the clippy job | 7 min off the tests job (D) | To do, after the profile is chosen: one cache family, saved by one job |
| `assets.yml` compiles the test build again for `bake::`, which `ci.yml` runs on the same push | 9 to 11 min of a machine (M) | Branch `park/gate-doubles`, after the release cut |
| `field-casts.yml` does the same on its Linux leg | One slot for each push that touches ballistics | Same branch |

**The running, after the lock:** the sum over tests is 2,048 s of thread time, 1,530 s of processor time (M). Eleven tests take 639 s. The last four minutes use 60 % of the machine: network tests sleep a real millisecond a server tick, one test after another, and five crash-report tests wait for a child. 32 million thread switches. **Still open:** the systems of a whole-app test in turn on one thread, and 6 and 8 test threads. Run `gate-c1` was to measure them and says nothing: the test program was copied out of `target/`, where it no longer finds `assets/`, and 896 tests failed. Next time run it in place or set `BEVY_ASSET_ROOT`.

**With the lock, the profile and the tool tests' move, the tests job is about 17 minutes** (D: 1 of setup, 6 of building, 9 to 10 of running).

## Splitting the crate: the numbers so far

- 147,054 lines of code and 155,652 of tests in 87 top modules; 66 of them (137,168 lines) form one loop (D).
- The library: 258 s and 7.2 GB; the test build: 381 s and 10.3 GB, both without LTO and line tables (M).
- Cheapest border: the simulation below (59 modules, 84,044 lines), what players see and hear and the network above (28 modules, 63,010). 95 references to turn round, 747 items made public in 2,705 places, 94 used the wrong way by tests (D).
- It does not cut the hosted compile: the lower crate is compiled as a library and again for its tests. It cuts peak memory and the local edit loop.
- Another pattern: 15 % of the library's generated code is the reading of data files; 291 of about 470 readers are generated four times over (M).
