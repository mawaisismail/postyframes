# Memory and speed

No comparisons with other tools are made here.

## Memory

- Each ffmpeg process took about 160 MB whatever its thread count, and the program itself about 150 MB (measured, one Mac, v0.5). Fewer encoders save memory and cost time.
- `render --light` uses one encoder.
- One early bug: the limit on encoders was never applied, so 14 ran at once. An earlier memory figure had counted only the largest process: **sum all processes.**
- A rare freeze (and a second form that exits with a borrow error) came from parallel loops running inside a once-only cell: a waiting worker picked up another frame that needed the same slot. Never start work-stealing loops while holding such a lock.

## Encoder

Closed on 25 December 2026: the setting stays x264 veryfast, CRF 16, slices, 3 threads.

| 12 films of 10 s, one 10-core Apple laptop, 3 rounds, median | Sum of wall times | Processor time |
|---|---|---|
| today's setting | 77.5 s | 298 s |
| no slices, one thread | 83.0 s | 294 s |
| the same with `subme=1:ref=2` | 79.0 s | 274 s |

The cheaper settings made whole films slower, likely because a one-thread encoder cannot use idle cores (not proven). One also made a file 11.5% larger. Small text drifting slowly lost 0.28 VMAF with `subme=1`.

**Lesson:** less processor time is not a shorter film. Judge a setting by whole films on a quiet machine.

**VMAF trap:** give both inputs the same colour tags (`setparams`), or ffmpeg converts one and the score moves by up to 0.9.

## Hardware encoding (web reading, not run)

- On drawn flat content, one report found Apple's encoder needs about 5 times the bit rate of x264 for the same VMAF ([HyperFrames PR 9338](https://github.com/heygen-com/hyperframes/pull/9338)); another found x264 veryfast needs 2 to 5 times fewer bytes on camera clips ([Immich](https://github.com/epheterson/immich-apple-silicon/issues/162)).
- We found no vendor promise that hardware encoders give the same bytes twice.
- Session limits exist on consumer NVIDIA cards ([matrix](https://developer.nvidia.com/video-encode-and-decode-gpu-support-matrix-new)).

## Hardware encoding (run here: `render --encoder chip`)

One Apple M1 Max, macOS 27.2.1, ffmpeg 9.1, `h264_videotoolbox`, `PF_CORES=3`. Whole films in turns after one warm-up, 5 rounds, medians, load 5 to 10 at the start of each run (10 cores). Clock seconds / processor seconds, size of the file:

| Film | Processor (x264) | Chip, `-q:v 75` | Chip, `-q:v 90` (used) |
|---|---|---|---|
| `release-notes`, 12 s | 4.5 / 13.9, 2.3 MB | 5.6 / 10.2, 2.5 MB | 5.9 / 10.9, 5.4 MB |
| `kite.html`, 10 s | 2.5 / 12.7, 3.7 MB | 3.5 / 8.3, 2.9 MB | 3.8 / 8.4, 16.2 MB |
| `article-highlight`, 11.8 s | 11.6 / 38.7, 5.7 MB | 12.7 / 32.8, 9.5 MB | 12.6 / 33.2, 21.0 MB |
| `product-demo-3d`, 12.8 s | 19.0 / 59.4, 7.4 MB | 19.2 / 47.8, 4.9 MB | 19.2 / 48.3, 19.9 MB |

- **No film got faster.** The chip saves 14 to 33% of the processor time and takes 1 to 52% more clock time. One second of 1080p alone: 0.14 s with x264, 0.33 s on the chip.
- **SSIM and VMAF hide a fault that people see.** At `-q:v 75` both are about level with x264, yet the dither of soft gradients falls into flat 16-pixel blocks. Count them instead: of the blocks that are not one single tone in a lossless render, how many are one after encoding? On a soft dark gradient: x264 6%, `-q:v` 75 81%, 85 23%, 88 20%, 90 2%.
- **No setting gave clean gradients at up to 1.5 times the size of x264.** Tried on five films: `-q:v` 80, 82, 85 and 88, a target bit rate with and without `-spatial_aq`, `-qmin`, `-qmax`. `-q:v 85` was 1.3 to 2.5 times as large and still left 19 to 35% flat blocks where x264 left 6 to 15%.
- `--draft` stays at `-q:v 65`: a draft is for a quick look, and x264 with the draft setting also flattens 41% of these blocks.
- The same film gave files of different size in two runs: the chip does not write the same bytes twice.
- ffmpeg 9 converts the colours of untagged raw frames when the output asks for BT.709. The trial that decodes its six frames and compares them caught this in a test.

NVENC, Quick Sync, AMF and VA-API are tried at run time but were never run by us.

## Same film, same picture

- In Rust, + - * / and sqrt are exactly defined; sin, cos, exp, powi may differ between platforms ([f32 docs](https://doc.rust-lang.org/std/primitive.f32.html)). Use your own functions for those, no fast-math, fixed merge order, and a test that hashes the result ([Box2D on determinism](https://box2d.org/posts/2024/08/determinism/)).
- Stored finished seconds are keyed by version, size and date of the program. A separate drawing number would keep them over an update, but only with a release test that draws a fixed set and compares checksums. Proposal, not built.
- Floating point sums in another order give other bytes, so "skip unchanged work" can change pictures.

## Closed, not worth it (measured or estimated on 12 films)

Not redoing unchanged shadows (about 3% of drawing time); keeping still triangles on the graphics chip (0.6%); projecting on the chip (11% ceiling, half expected); reusing a still camera's work. Finding soft slopes is the largest single cost in the drawing, and no cheap cut was found.

## How to time a change

- Same machine, quiet (nothing else on the graphics chip or processor), both versions in turns, warm-up not counted, at least three rounds, fresh folder for each run.
- A race run while other programs held the graphics chip was thrown away.
- Judge by wall time of whole films; report processor time separately.

## Not proven

All figures are from one Apple computer. Linux, Windows and other graphics chips were not timed.
