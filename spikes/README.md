# Spikes

Throwaway test code, not the start of the product. All of it needs AVX2.

`look/` draws scenes written in the language. Run it inside that folder:

```bash
RUSTC_BOOTSTRAP=1 RUSTFLAGS="-C target-cpu=x86-64-v3" cargo run --release -- scenes/islands.zs --picture picture --out islands.png
```

- `--picture` takes any definition in the scene, such as `cartoon` or `check_drawing`.
- `--size 960x540`, `--threads 1`, `--time 2.5` and `--runs 3` also work.
- `--save <folder>` keeps work between runs. Use a private folder, because it holds machine code that gets run.
- `BRUTE=1` draws the slow reference picture, and `CHECK=1` tests the region programs.

[`look/GUIDE.md`](look/GUIDE.md) explains the language. `look/check.py` draws every scene with and without the engine's shortcuts and fails if they differ: run it after any change to the engine, and `look/check_edits.py`, which does the same for chains of edits with saved work. `look/try.py` changes a scene, draws it next to a reference picture, and reports facts about it: what can't be seen, where each named thing is, and why a pixel has its colour. It needs Python with Pillow and NumPy.

`render/` is an older garage renderer with hand-written shapes, kept for its video tests. `e2e.sh` renders and encodes a clip and needs `SvtAv1EncApp` (4.3.0). `flicker.py` compares two clips.

`mathc/` is the first test of compiling plain math.
