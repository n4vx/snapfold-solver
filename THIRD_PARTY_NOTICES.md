# Third-party notices

The solver links these libraries. Each is listed with the licence it is published
under; their full licence texts are in their own repositories (and in the crates
published on crates.io).

## The engine

**postflop-solver** — AGPL-3.0. Written by b-inary
(https://github.com/b-inary/postflop-solver), used in mattallty's maintained fork
(https://github.com/mattallty/postflop-solver), unmodified, at commit
`868bb2efe9fbfd4949987415ad33b5dac1b61388`. This project fetches that exact commit
from n4vx's copy of the fork (https://github.com/n4vx/postflop-solver, tag
`snapfold-pin`), kept so the commit stays reachable.

## Rust libraries

Generated with `cargo metadata` for all three builds (the single-threaded and
multithreaded WebAssembly builds, and the native build the hosted solver runs).
`cargo metadata` lists every library the builds can resolve, so a few here may not
end up linked into a given binary; none is left out.

| Library | Version | Licence | Source | Used by |
|---|---|---|---|---|
| aho-corasick | 1.1.5 | Unlicense OR MIT | https://github.com/BurntSushi/aho-corasick | browser (multithreaded), hosted, browser (single-threaded) |
| bumpalo | 3.20.4 | MIT OR Apache-2.0 | https://github.com/fitzgen/bumpalo | browser (multithreaded), hosted, browser (single-threaded) |
| cc | 1.15.0 | MIT OR Apache-2.0 | https://github.com/rust-lang/cc-rs | browser (multithreaded), hosted |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | https://github.com/rust-lang/cfg-if | browser (multithreaded), hosted, browser (single-threaded) |
| crossbeam-channel | 0.5.17 | MIT OR Apache-2.0 | https://github.com/crossbeam-rs/crossbeam | browser (multithreaded) |
| crossbeam-deque | 0.8.8 | MIT OR Apache-2.0 | https://github.com/crossbeam-rs/crossbeam | browser (multithreaded), hosted |
| crossbeam-epoch | 0.9.21 | MIT OR Apache-2.0 | https://github.com/crossbeam-rs/crossbeam | browser (multithreaded), hosted |
| crossbeam-utils | 0.8.23 | MIT OR Apache-2.0 | https://github.com/crossbeam-rs/crossbeam | browser (multithreaded), hosted |
| either | 1.19.0 | MIT OR Apache-2.0 | https://github.com/rayon-rs/either | browser (multithreaded), hosted |
| find-msvc-tools | 0.1.18 | MIT OR Apache-2.0 | https://github.com/rust-lang/cc-rs | browser (multithreaded), hosted |
| futures-core | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs | browser (multithreaded) |
| futures-task | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs | browser (multithreaded) |
| futures-util | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs | browser (multithreaded) |
| getrandom | 0.4.4 | MIT OR Apache-2.0 | https://github.com/rust-random/getrandom | hosted |
| itoa | 1.0.19 | MIT OR Apache-2.0 | https://github.com/dtolnay/itoa | browser (multithreaded), hosted, browser (single-threaded) |
| jobserver | 0.1.36 | MIT OR Apache-2.0 | https://github.com/rust-lang/jobserver-rs | browser (multithreaded), hosted |
| js-sys | 0.3.107 | MIT OR Apache-2.0 | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys | browser (multithreaded) |
| libc | 0.2.192 | MIT OR Apache-2.0 | https://github.com/rust-lang/libc | browser (multithreaded), hosted |
| memchr | 2.8.4 | Unlicense OR MIT | https://github.com/BurntSushi/memchr | browser (multithreaded), hosted, browser (single-threaded) |
| once_cell | 1.21.4 | MIT OR Apache-2.0 | https://github.com/matklad/once_cell | browser (multithreaded), hosted, browser (single-threaded) |
| pin-project-lite | 0.2.19 | Apache-2.0 OR MIT | https://github.com/taiki-e/pin-project-lite | browser (multithreaded) |
| pkg-config | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/pkg-config-rs | browser (multithreaded), hosted |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | https://github.com/dtolnay/proc-macro2 | browser (multithreaded), hosted, browser (single-threaded) |
| quote | 1.0.47 | MIT OR Apache-2.0 | https://github.com/dtolnay/quote | browser (multithreaded), hosted, browser (single-threaded) |
| r-efi | 7.2.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | https://github.com/r-efi/r-efi | hosted |
| rayon | 1.12.0 | MIT OR Apache-2.0 | https://github.com/rayon-rs/rayon | browser (multithreaded), hosted |
| rayon-core | 1.13.0 | MIT OR Apache-2.0 | https://github.com/rayon-rs/rayon | browser (multithreaded), hosted |
| regex | 1.13.2 | MIT OR Apache-2.0 | https://github.com/rust-lang/regex | browser (multithreaded), hosted, browser (single-threaded) |
| regex-automata | 0.4.19 | MIT OR Apache-2.0 | https://github.com/rust-lang/regex | browser (multithreaded), hosted, browser (single-threaded) |
| regex-syntax | 0.8.12 | MIT OR Apache-2.0 | https://github.com/rust-lang/regex | browser (multithreaded), hosted, browser (single-threaded) |
| rustversion | 1.0.23 | MIT OR Apache-2.0 | https://github.com/dtolnay/rustversion | browser (multithreaded), hosted, browser (single-threaded) |
| serde | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde | browser (multithreaded), hosted, browser (single-threaded) |
| serde_core | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde | browser (multithreaded), hosted, browser (single-threaded) |
| serde_derive | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde | browser (multithreaded), hosted, browser (single-threaded) |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | https://github.com/serde-rs/json | browser (multithreaded), hosted, browser (single-threaded) |
| shlex | 2.0.1 | MIT OR Apache-2.0 | https://github.com/comex/rust-shlex | browser (multithreaded), hosted |
| slab | 0.4.12 | MIT | https://github.com/tokio-rs/slab | browser (multithreaded) |
| syn | 3.0.10 | MIT OR Apache-2.0 | https://github.com/dtolnay/syn | browser (multithreaded), hosted, browser (single-threaded) |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | https://github.com/dtolnay/unicode-ident | browser (multithreaded), hosted, browser (single-threaded) |
| wasm-bindgen | 0.2.130 | MIT OR Apache-2.0 | https://github.com/wasm-bindgen/wasm-bindgen | browser (multithreaded), hosted, browser (single-threaded) |
| wasm-bindgen-macro | 0.2.130 | MIT OR Apache-2.0 | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro | browser (multithreaded), hosted, browser (single-threaded) |
| wasm-bindgen-macro-support | 0.2.130 | MIT OR Apache-2.0 | https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support | browser (multithreaded), hosted, browser (single-threaded) |
| wasm-bindgen-rayon | 1.3.0 | Apache-2.0 | https://github.com/RReverser/wasm-bindgen-rayon | browser (multithreaded) |
| wasm-bindgen-shared | 0.2.130 | MIT OR Apache-2.0 | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared | browser (multithreaded), hosted, browser (single-threaded) |
| wasm_sync | 0.1.2 | MIT OR Apache-2.0 | https://github.com/DouglasDwyer/wasm_sync | browser (multithreaded) |
| web-sys | 0.3.107 | MIT OR Apache-2.0 | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys | browser (multithreaded) |
| zmij | 1.0.23 | MIT | https://github.com/dtolnay/zmij | browser (multithreaded), hosted, browser (single-threaded) |
| zstd | 0.12.4 | MIT | https://github.com/gyscos/zstd-rs | browser (multithreaded), hosted |
| zstd-safe | 6.0.6 | MIT/Apache-2.0 | https://github.com/gyscos/zstd-rs | browser (multithreaded), hosted |
| zstd-sys | 2.2.0+zstd.1.6.0 | BSD-3-Clause AND BSD-2-Clause | https://github.com/gyscos/zstd-rs | browser (multithreaded), hosted |

Where a licence offers a choice (for example `MIT OR Apache-2.0`), this project
uses the library under any of those terms; all of them are compatible with
distributing the result under the AGPL-3.0.
