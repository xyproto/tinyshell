# tinyshell

A small shell for packaging. It is the language of the `TINYBUILD` files and of `makep` in [Tiny Hat](https://github.com/xyproto/tinyhat).

* Every variable is a list, and a variable never splits into words or turns into a glob.
* A failing command stops the function or script that ran it, and the error names the file, the line and the command.
* Variables that are not set are errors.
* It has commands+blocks for changing and/or creating directories, like `cd dir { ... }` and `in dir { ... }`.
* Specialzied syntax for working with flags, like `flags CFLAGS CXXFLAGS add -O3`.

### Build

    cargo build --release

### Test

    PATH=$PWD/target/release:$PATH target/release/tinyshell test.tsh

### General info

* License: BSD-3-Clause
* Version: 1.1.1
