# Vulkan opening benchmark and optimization review

Source: out/manual-tests/logs.zip, menu-v0.2.985-20261229-185025-b4c67e46/native-errors.log. All numbers predate this change. Compare the opening_10s record with session 052101. Do not count explicit repeats as newly prepared frames.

| Opening | FPS | 1% low | APS |
|---|---:|---:|---:|
| Previous |152.085|79.083|119.909|
| Latest |175.260|94.566|119.873|
| Latest excluding repeats |141.768|90.606|119.873|

10.002291 seconds, 1753 presents, 335 repeats and 1199 updates. Target 3.333 ms vs 5.706 ms per present. 92 detailed RBO_ENTRY samples average 6.112 ms guest, including 2.490 in 00447720, 2.030 other, 0.579 in 004483E0 and 0.421 in 00446740. Different sampling populations. No GPU timestamps. Entire area 17.493 s, 172.643 FPS, 98.808 low, 119.935 APS. Queue 121 rebuilt, 1503 geometry reuse, 305 identical. Area hitch 189.074 ms, ReadFile peak 26.357 ms, file work 70.908 ms, texture work 24.809 ms. Five nearby slow closes about 48 ms. Do not add overlapping counters.

Builder job 20261229-184745-742d53be, development v0.2.985. About 137 s wall time. Preparation 37.415 s, snapshot 0.876 s, compilation 95.189 s. Parallel guest groups 0 through 5 took 84.0, 82.8, 82.6, 84.8, 70.1 and 66.7 s. Host 21.7, runtime 18.2, render 6.3, binary 5.9 s. Asynchronous history 8.166 s. Do not sum concurrent jobs. Review group 3 and preparation first.

## Coverage by original priority

1. 00447720 record lookup and return sequences guarded by recognized instruction patterns. Full routine still contains scalar paths.
2. 00446740 argument setup at 446758 and 446768. Retain original calls.
3. Attribute other guest work by owner in RBO_OTHER_WINDOW.
4–5. Validate cached geometry before packing and retain compatible plans. No unconditional bypass of guest preparation between ticks. Mutable guest state still requires execution.
6–7. Local dispatch and direct forward paths for hot owners, excluding recursive links.
8. Paired accesses with scalar fallback on invalid ranges and page boundaries.
9. Compare canonical full-width extended values, preserve signed zero equality and exceptional fallback. Arithmetic cache keys include x87 state.
10. Fuse recognized instruction sequences including return tails. Preserve observable flags and step budgets.
11–20. 004483E0, 00401850, 0043AF10, 0043B0A0, 004470E0, 0040FAD0, 00464C70, 00440550, 00428AA0 and 00427B60 are follow-up profiling targets. Shared dispatch, transformation and memory improvements apply only where patterns match. Individual full specializations remain unverified or pending.
21–24. Reuse staging, compare packed data, avoid single-draw copies and redundant bindings, remove state-change vector allocations.
25–28. Vulkan plan retention, completed submission retirement, texture lifetime and RGBA copies. No forced waits or Present policy change. Composition and Present need GPU measurements.
29–30. Shared frontend benefits eligible effects. No reordering blended draws. Magnum Break, Thunder Storm and backend comparisons pending.
31–32. Separate close and read timing. Start PAC read-ahead after sequential access, release speculative windows on seeks. Handle closure remains synchronous.
33–34. Reuse scratch capacity and bounded transform results.
35–38. Group empty-slot scans and track hitch categories. Enemy waves, simultaneous effects, cold starts and Stage 6 Area 4 require new measurements.
39–41. Selective inline paths. Optional -GuestThinLto and -GuestPgo train or use for optimized -BuildOnly experiments. Merge training data externally into target/guest-pgo/gameplay.profdata before use. Neither enabled by default.
42–46. Paired loads/stores, restricted register and flag fusions, bounded direct dispatch. Global constant propagation, dead-write elimination and instruction-cache measurements remain open.
47. Exact grouped byte comparisons only. No replacement of x87 arithmetic with lower precision SIMD.
48. Reuse owner lookup, expose cache and hitch counters. Measure profiler overhead separately.

Validation still required: type checking, Rust tests, generated vs scalar state and framebuffer comparison, repeated idle and combat runs at 120 APS. Compare non-repeat FPS separately and inspect per-owner costs before attributing gains.
