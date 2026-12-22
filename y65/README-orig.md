# y65: Yet another 6502 emulator

[![pipeline status](https://gitlab.com/seapeaemm/y65/badges/main/pipeline.svg)](https://gitlab.com/seapeaemm/y65/-/commits/main)

y65 is yet another emulator for the [MOS Technology 6502](https://en.wikipedia.org/wiki/MOS_Technology_6502)
processor written in [Rust](https://en.wikipedia.org/wiki/Rust_(programming_language)) It emulates all 
documented opcodes of the
NMOS 6502 (including decimal mode and JMP bugs) and correctly implements the ROR instruction.

To try it out, clone this repository and type `cargo build` and `target/debug/y65 examples/hello.bin 65506`
to see an example "Hello, World!" program. (It should exit upon trying to execute an illegal opcode.)
For interactive programs, consider using the `runme-y65` script that temporarily
places the terminal in raw mode.

## Pros
* Fast. Emulates a ~ 1 GHz 6502 on an M1 Macbook Pro.
* Currently requires no dependencies beyond a Rust compiler.

## Cons
* There is currently not much functionality beyond the CPU emulator.

## Tests

Unit tests have been translated from
[https://github.com/SingleStepTests/65x02](https://github.com/SingleStepTests/65x02).
All translation errors are mine.
