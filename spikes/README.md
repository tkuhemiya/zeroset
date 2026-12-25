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

Flags: `--draft`, `--h 540`, `--threads N`, `--cam orbit|still`, `--keep` (redraw only the tiles that changed), `--share 0.25` (with `--keep`: redraw that share of tiles instead), `--carry` (reuse shadow results from the last frame), `--carry-colour` (reuse whole colours, slower), `--speed 5` (faster camera), `--untidy` (older normals and edge smoothing), `--grid` (world grid in place of tile lists), `--base` (grid with every later improvement off), `--noprune` (brute force; needs `--grid`). Building with `--features stats` adds time per stage.

`e2e.sh` renders and encodes together. It needs `SvtAv1EncApp`, built from https://gitlab.com/AOMediaCodec/SVT-AV1 (4.3.0 was used here).

`flicker.py a.y4m b.y4m` compares two 1080p clips frame by frame and needs numpy.

`mathc/` compiles plain arithmetic to machine code and works out boxes and steepness from the formula alone. Run it with `RUSTC_BOOTSTRAP=1 RUSTFLAGS="-C target-cpu=x86-64-v3" cargo run --release` inside that folder. It needs AVX2.

`look/` runs scenes written in the language. Inside that folder:

```bash
RUSTC_BOOTSTRAP=1 RUSTFLAGS="-C target-cpu=x86-64-v3" cargo run --release -- scenes/islands.zs --picture picture --out islands.png
```

`--picture` picks any definition in the file, such as `cartoon` or `neon`. `--size 960x540`, `--threads 1`, `--time 2.5` and `--runs 3` also work. Set `NO_CULL=1` to turn off skipping. It needs AVX2.
