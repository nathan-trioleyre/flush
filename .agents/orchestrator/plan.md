# Project Plan - Optimization of Flush Compiler & Parser Speed

## Objective
Coordinate the exploration, optimization, and verification of compilation speed for the Flush language parser and compiler, achieving at least a 1.5x throughput speedup on files with >= 10,000 lines of code, while preserving 100% behavioral correctness.

## Orchestration Pattern: Project Pattern (Dual Track)
We will split the work into two concurrent tracks:
1. **E2E Testing Track**: Designs a comprehensive opaque-box test suite and the automated benchmarking suite (R1).
2. **Implementation Track**: Profiler analysis (R3), code optimization (R2), correctness testing, and adversarial coverage hardening (Phase 2).

---

## Roadmap & Milestones

### Milestone 1: Exploration & Benchmarking Design (Dual Track Setup)
* **Goal**: Identify language features, define compiler stage hooks (Lexing, Parsing, AST Optimization, Code Gen), and design the automated benchmarking infrastructure.
* **Owner**: E2E Testing Orchestrator / Implementation Orchestrator
* **Output**: `TEST_INFRA.md` containing feature inventory, layout, and benchmarking design.

### Milestone 2: E2E Test & Benchmark Suite Implementation
* **Goal**: Implement the automated benchmarking tool and the 4 tiers of test cases (Tier 1: Feature Coverage, Tier 2: Boundary cases, Tier 3: Pairwise combinations, Tier 4: Real-world workloads).
* **Owner**: E2E Testing Orchestrator
* **Output**: `TEST_READY.md` signifying the test suite is ready to be run, and the benchmarking tool.

### Milestone 3: Hotspot Profiling & Baseline Measurement
* **Goal**: Compile the current codebase, run the benchmarking suite to establish baseline performance, and profile compilation bottlenecks.
* **Owner**: Implementation Orchestrator
* **Output**: Performance baseline in `benchmark_results.md` (initial draft) and bottleneck analysis.

### Milestone 4: Implementation of Performance Optimizations
* **Goal**: Implement compiler/parser optimizations to eliminate redundant copies/clones, optimize lookaheads, improve memory layouts, and reserve capacities.
* **Owner**: Implementation Orchestrator (Worker)
* **Output**: Optimized codebase passing all existing tests and new E2E tests.

### Milestone 5: Verification & Adversarial Coverage Hardening
* **Goal**: Verify 1.5x speedup, run the Forensic Auditor, and perform Phase 2 adversarial testing (Tier 5) to eliminate white-box code coverage gaps.
* **Owner**: Implementation Orchestrator (Challengers + Reviewers)
* **Output**: Final `benchmark_results.md` showing speedups, clean Auditor report, and final release.

---

## Coordination & Flow
* **Test Suite Signal**: The Implementation Track's final milestone will not begin until the E2E Testing Track publishes `TEST_READY.md`.
* **Execution Gating**: The Forensic Auditor's verdict must be clean, and a minimum of 1.5x speedup must be verified before the project is declared complete.
