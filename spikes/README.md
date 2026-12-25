# Spikes

Throwaway code that answers speed questions for [docs/research.md](../docs/research.md). It is not the start of the product.

`render/` is a CPU renderer with a hand-written stand-in garage at the light, medium and heavy levels. It uses nightly SIMD on a stable compiler, hence `RUSTC_BOOTSTRAP`.

```bash
cd spikes/render && RUSTC_BOOTSTRAP=1 RUSTFLAGS="-C target-cpu=native" cargo build --release
```

Use `-C target-cpu=x86-64-v3` for the AVX2 build.

| Command | What it does |
|---|---|
| `render-spike bench --level medium --cam still` | Median time per frame, by stage |
| `render-spike ppm --level heavy --cam still --out x.ppm` | One still |
| `render-spike y4m --frames 90` | Raw video on stdout |
| `micro` | Interpreter against compiled code |

Flags: `--draft`, `--h 540`, `--threads N`, `--cam orbit|still`, `--keep` (redraw only the tiles that changed), `--grid` (world grid in place of tile lists), `--base` (grid with every later improvement off), `--noprune` (brute force; needs `--grid`). Building with `--features stats` adds time per stage.

`e2e.sh` renders and encodes together. It needs `SvtAv1EncApp`, built from https://gitlab.com/AOMediaCodec/SVT-AV1 (4.3.0 was used here).
