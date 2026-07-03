# ADR 0002: Fast Non-Cryptographic Hashing, Zero-Allocation AST parsing, Constant Folding, and VM Instruction optimizations

## Context

Following the transition to a high-performance Register-based VM, profiling identified several allocation and computational hotspots:
1. **Hashing Overhead**: Rust's standard `HashMap` uses SipHash 1-3 to prevent HashDoS attacks, which incurs substantial cryptographic computation overhead. For language runtimes where keys are typically program identifiers or user-defined string dictionary keys, this cryptographic security is unnecessary and slows down global lookups and dictionary operations.
2. **AST Allocations**: The original parser cloned tokens and allocated heap-allocated `String` instances for every identifier and string literal. These heap allocations during parsing and compiling became a major performance bottleneck.
3. **Redundant Bytecode Generation**: Mathematical expressions containing constants (e.g. `2 * 3 + 4`) were compiled to VM bytecode operations and executed at runtime, wasting CPU cycles on operations that can be resolved statically.
4. **Bytecode Decoding and Dispatch Overhead**: Decoding a packed `u32` bytecode instruction on every VM step required bit-shifting and masking, plus an expensive lookup match (`Opcode::from_u8`) to map raw bytes back to Opcode variants.
5. **Builtin String Lookups**: Builtin calls cloned string identifiers and performed linear string matching inside `call_builtin` on every single invocation.

## Decisions

### 1. FNV-1a Fast Hasher
We replaced the standard SipHash hasher inside `HashMap` with the Fowler-Noll-Vo (FNV-1a) hash function. We introduced a custom `FastHashMap` type alias defined in [hash.rs](file:///home/ntrioleyre/Documents/projects/flush/src/hash.rs):
- **FNV-1a Algorithm**: Operates on a rolling multiplication and XOR pattern over bytes:
  $$\text{hash} = (\text{hash} \oplus \text{byte}) \times 0x100000001b3$$
- **HashMap Integration**: Implements the `Hasher` and `BuildHasher` traits to seamlessly swap out the default hashing engine for VMs globals table, environments, and user dictionaries.

### 2. Zero-Allocation Lifetime Propagation
We refactored the Lexer, Parser, and AST nodes (`Statement` and `Expr`) to hold borrowed string slices (`&'a str`) referencing the original program source code:
- **Lifetime Refactoring**:
  - `TokenKind<'a>` and `Token<'a>` carry lifetimes instead of owning `String`.
  - `Statement<'a>` and `Expr<'a>` propagate lifetimes to hold borrowed slices for variable names, functions, and string literals.
- **Value Ownership & Leak Strategy**:
  - To safely allow compiling and interpreting loaded files without borrow conflicts, the source code files are read as owned `String` and leaked to `&'static str` (using `Box::leak(content.into_boxed_str())`). This keeps the source text valid for the lifetime of the program, satisfying the borrow checker while eliminating clone overheads.
  - To prevent local borrows of vectors, `tokenize()` and `parse()` consume the inner collection (`std::mem::take`) and return it by value.

### 3. Constant Folding & Dead-Code Elimination
We built an AST-to-AST optimization pass in [optimizer.rs](file:///home/ntrioleyre/Documents/projects/flush/src/compiler/optimizer.rs):
- **Constant Folding**: Statically evaluates math (`+`, `-`, `*`, `/`, `//`, `%`, `^`), logic, and comparisons (`<`, `>`, `==`, `/=`, `<=`, `>=`) if both operands are literals.
- **Dead-Code Elimination**:
  - Prunes `while (false)` loops.
  - Inlines the matching branch of `if (true)` or `if (false)` conditionals and discards unreachable paths.

### 4. Struct-based Pre-decoded Instructions
We introduced a structured `Instruction` representation to replace packed `u32` bytecode:
- **Instruction Layout**: Represents instructions directly as a 4-byte `Instruction` struct (`op: Opcode`, `a: u8`, `b: u8`, `c: u8`) using `repr(C)`.
- **Pre-decoded Fields**: Eliminates all runtime decoding shifts, masking, and `Opcode::from_u8` matches in the VM hot loop. Direct fields are accessed instantly, while wider operands like `bx` or `sbx` are computed on-demand using zero-overhead helper methods (`ins.bx()`, `ins.sbx()`).

### 5. Builtin Function Enum Dispatch
We replaced the string-based representation of builtins (`Value::Builtin(Rc<str>)`) with a lightweight `BuiltinFn` enum:
- **Enum Representation**: `Value::Builtin(BuiltinFn)` wraps a 1-byte copyable enum variant.
- **Fast Matching**: Resolves builtins at parse/link time, replacing dynamic string comparisons inside the VM call dispatch with a direct match on the `BuiltinFn` enum.
- **Preallocated Call Stack**: Pre-allocated 8192 registers on initialization in the VM to prevent dynamic vector resizing allocations under deep call stacks.

## Consequences

- **Zero-Allocation Pipeline**: The lexing and parsing phases are now completely allocation-free for identifiers and literal values, resulting in significantly faster compilation speeds.
- **Static Resolution**: Constant math expressions are reduced to simple constant loads, avoiding dynamic ALU instructions entirely.
- **Zero-Decode Dispatch Loop**: Bytecode dispatch is now a simple, branch-predictor friendly structure dereference, completely removing decoding overhead.
- **High-Performance Builtins**: Builtin calls run on highly efficient enum matches with zero allocation footprint.
- **Reduced Hash Overhead**: HashMap insertions and lookups now execute in fewer CPU cycles, yielding faster VM execution for globals and dictionaries.
- **Removed Codebase Redundancy**: Deleted the previous tree-walk interpreter entirely from `src/interpreting/` along with its CLI `--tree-walk` flags, establishing the Register VM as the sole execution engine.
