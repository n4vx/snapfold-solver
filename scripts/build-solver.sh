#!/usr/bin/env bash
# Builds the postflop solver (solver/, Rust) to WebAssembly, into public/solver/.
#
#   public/solver/st/   single-threaded — works everywhere, the fallback
#   public/solver/mt/   multithreaded (wasm-bindgen-rayon) — only used when the
#                       page is cross-origin isolated (SharedArrayBuffer)
#
# The output is COMMITTED: deployment is `vercel deploy` from this Mac, and the
# Vercel build machine has no Rust. Re-run this after touching solver/ and
# commit public/solver/ with it.
#
# Needs: rustup with stable + nightly (rust-src), the wasm32-unknown-unknown
# target, and wasm-pack. ~/.cargo/bin is put on PATH here.
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CRATE="$ROOT/solver"
OUT="$ROOT/public/solver"

build_st() {
  echo "── single-threaded"
  # simd128: ~1.5x faster here (2.80 -> 1.85 s/iteration on the 25bb bench);
  # Safari 16.4+, Chrome 91+, Firefox 89+.
  (cd "$CRATE" && RUSTFLAGS="-C target-feature=+simd128" \
    wasm-pack build --release --target web --no-typescript \
    --out-dir "$CRATE/pkg-st" --out-name solver)
  rm -rf "$OUT/st" && mkdir -p "$OUT/st"
  cp "$CRATE/pkg-st/solver.js" "$CRATE/pkg-st/solver_bg.wasm" "$OUT/st/"
}

build_mt() {
  echo "── multithreaded"
  # Atomics + shared memory, std rebuilt with them (nightly only). 4GB is the
  # wasm32 ceiling; shared memory must declare a maximum up front.
  (cd "$CRATE" && \
    CARGO_UNSTABLE_BUILD_STD=panic_abort,std \
    RUSTFLAGS="-C target-feature=+atomics,+bulk-memory,+mutable-globals,+simd128 -C link-arg=--shared-memory -C link-arg=--import-memory -C link-arg=--max-memory=4294967296 -C link-arg=--export=__wasm_init_tls -C link-arg=--export=__tls_size -C link-arg=--export=__tls_align -C link-arg=--export=__tls_base" \
    rustup run nightly wasm-pack build --release --target web --no-typescript \
      --out-dir "$CRATE/pkg-mt" --out-name solver \
      --features threads)
  rm -rf "$OUT/mt" && mkdir -p "$OUT/mt"
  cp -R "$CRATE/pkg-mt/solver.js" "$CRATE/pkg-mt/solver_bg.wasm" "$CRATE/pkg-mt/snippets" "$OUT/mt/"
  # The thread helper imports its parent module as the directory '../../..',
  # which a bundler resolves through package.json. Served as plain files there
  # is no such thing — and on Vercel the SPA rewrite would answer with
  # index.html — so name the file.
  sed -i '' "s|import('../../..')|import('../../../solver.js')|" "$OUT"/mt/snippets/*/src/workerHelpers.js
  grep -q "import('../../../solver.js')" "$OUT"/mt/snippets/*/src/workerHelpers.js
}

case "${1:-all}" in
  st) build_st ;;
  mt) build_mt ;;
  all) build_st; build_mt ;;
  *) echo "usage: $0 [st|mt|all]"; exit 1 ;;
esac

cp "$CRATE/LICENSE" "$OUT/LICENSE"
echo "── sizes"
find "$OUT" -type f \( -name '*.wasm' -o -name '*.js' \) -exec ls -l {} \; | awk '{print $5, $9}'
