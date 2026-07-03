# Project Context: Flush Language & Compiler Architecture

## Language Features
Flush is a programming language written in Rust. It has the following syntactic features:
* **Types**: Integer (`Int`), Float (`Float`), Boolean (`Boolean`), String (`String`), List (`List`), and Dictionary (`Dictionnary`, using `FastHashMap`).
* **Variables**: Def (`def name = expr`), Assignment (`name = expr`), Index Assignment (`expr[expr] = expr`).
* **Functions**: Definitions (`def name(arg1, arg2) { ... }`), Return (`return expr`), and Calls (`name(arg1, arg2)`).
* **Control Flow**: If-Else (`if (expr) { ... } else { ... }`), While loops (`while (expr) { ... }`), For-In loops (`for (name in expr) { ... }`), and Break (`break`).
* **Imports**: Module loading (`load "path"`).
* **Operators**: Math (`+`, `-`, `*`, `/`, `//`, `%`, `^`), Comparisons (`<`, `>`, `==`, `/=`, `<=`, `>=`).

## Current Architecture
* **Lexer**: Zero-allocation lexer consuming `&'a str` source code.
* **Parser**: Zero-allocation parser generating an AST referencing `&'a str` names/literals.
* **Optimizer**: AST-to-AST optimizer performing constant folding and dead-code elimination.
* **Compiler**: Translates AST to VM bytecode consisting of pre-decoded C-representation `Instruction` structs.
* **VM**: Register-based VM executing instructions over flat registers/values. Integrates FNV-1a custom HashMap for global variables and inline caching for fast global variable lookups.

## Key Performance Requirements
* Automated benchmarking suite (R1) generating synthetic Flush programs of size 100 to 100,000 lines.
* Achieving at least 1.5x throughput speedup (lines/sec compiled) on programs >= 10,000 lines, preserving 100% correctness.
* Verification using profiling tools (cargo bench, microsecond counters) (R3).
