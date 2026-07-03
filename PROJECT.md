# Project: Flush Compiler Performance Optimization

## Architecture
The Flush compilation pipeline consists of the following components:
1. **Lexer** (`src/lexing/`): Tokenizes the `&'a str` source code.
2. **Parser** (`src/parsing/`): Parses tokens into an AST of `Statement` and `Expr` nodes.
3. **Optimizer** (`src/compiler/optimizer.rs`): Optimizes AST via constant folding/dead-code elimination.
4. **Compiler** (`src/compiler/`): Compiles optimized AST into a register-based VM bytecode function.

Data flows: `Source Code (&'a str)` -> `Tokens (Vec<Token<'a>>)` -> `AST (Vec<Statement<'a>>)` -> `Optimized AST (Vec<Statement<'a>>)` -> `BytecodeFunc`.

## Code Layout
- `src/lexing/`: Lexer module
- `src/parsing/`: Parser module
- `src/compiler/`: Optimizer and compiler logic
- `src/vm/`: Virtual machine runner
- `src/flush.rs`: Integration interface and main entry functions
- `src/main.rs`: CLI binary entry point

## Milestones
| # | Name | Scope | Dependencies | Status | Conv ID |
|---|------|-------|-------------|--------|---------|
| 1 | E2E Testing Track | Design E2E test harness & benchmarking tool. Generate 4 tiers of tests (Tier 1-4). Publish `TEST_READY.md`. | None | IN_PROGRESS | 4021eac9-d3a2-4d89-8817-9e24751e5d85 |
| 2 | Baseline Profiling | Establish compile stage baseline throughput (lines/sec) and identify hot allocation/computational spots. | M1 | IN_PROGRESS | 07211678-447f-41fc-baea-d6c8522b27fa |
| 3 | Optimization Implementations | Apply AST traversal, token traversal, allocations, and cloning optimization fixes. | M2 | PLANNED | TBD |
| 4 | Verification & Hardening | Verify >= 1.5x throughput speedup on >=10,000 line files. Perform Tier 5 white-box adversarial testing and integrity audits. | M3 | PLANNED | TBD |

## Interface Contracts
### Compiler Stage Timing Hook
To measure duration of Lexing, Parsing, AST Optimization, and Code Generation without VM execution, we require clear boundaries:
* `Lexer::tokenize(content: &str) -> Result<Vec<Token>, Error>`
* `Parser::parse(tokens: Vec<Token>) -> Result<Vec<Statement>, Error>`
* `Optimizer::optimize_program(ast: Vec<Statement>) -> Vec<Statement>`
* `Compiler::compile_program(ast: &Vec<Statement>, include_debug: bool) -> Result<BytecodeFunc, Error>`
These will be benchmarked individually by the Benchmarking Suite.
