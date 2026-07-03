# Scope: E2E Testing & Benchmarking Track

## Architecture & Responsibilities
The E2E Testing Track is responsible for creating a comprehensive, opaque-box, requirement-driven test suite (Tiers 1-4) and the automated compiler benchmarking suite as defined in `ORIGINAL_REQUEST.md`.
It must not depend on implementation design, but must interact via CLI/integration entry points.

## Milestones
| # | Name | Scope | Dependencies | Status |
|---|------|-------|-------------|--------|
| 1 | Test Harness & Benchmarks | Implement the benchmark tool (R1) generating Flush source files (100 to 100k lines) and measuring lexing/parsing/opt/codegen times. | None | PLANNED |
| 2 | Tier 1-4 Test cases | Implement at least 11 * N + max(5, N/2) tests covering features, boundary/corner cases, cross-features, and workloads. | M1 | PLANNED |
| 3 | Publish TEST_READY.md | Verify test runner passes and generate `TEST_READY.md` at project root. | M2 | PLANNED |

## Interface Contracts
- The benchmark runner must output individual times for: Lexing, Parsing, AST Optimization, Code Generation.
- The E2E tests must be executable via a unified test command and format documented in `TEST_INFRA.md`.
