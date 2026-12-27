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

Our own numbers for one Apple chip are in [encode-on-the-chip.md](encode-on-the-chip.md).

- On drawn flat content, one report found Apple's encoder needs about 5 times the bit rate of x264 for the same VMAF ([HyperFrames PR 9338](https://github.com/heygen-com/hyperframes/pull/9338)); another found x264 veryfast needs 2 to 5 times fewer bytes on camera clips ([Immich](https://github.com/epheterson/immich-apple-silicon/issues/162)).
- We found no vendor promise that hardware encoders give the same bytes twice.
- Session limits exist on consumer NVIDIA cards ([matrix](https://developer.nvidia.com/video-encode-and-decode-gpu-support-matrix-new)).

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

## One command that measures: `tools/measure.py`

`python3 tools/measure.py old/postyframes new/postyframes --json new.json`. Five films, one render of each that does not count, then five that do; the median counts. `--against earlier.json` tells how far a measurement is from an earlier one on the same computer.

- **Memory, all together** is the highest sum of the program and everything it started, at one moment. macOS and Linux are looked at every 10 ms (in practice 17 to 25 ms on a busy Mac), so a shorter peak can be missed; Windows keeps the peak itself. The three systems count differently (`phys_footprint`, anonymous and shared pages, committed memory): **compare versions on one system, never systems with each other.**
- **Memory, largest process** misses ffmpeg beside the program, but the system keeps it and nothing is missed.
- Checked with a program of known size (one process with 100 MB, two more with 200 MB each): 515 to 529 MB on the three systems, the rest is Python itself.

**The goal:** two measurements in a row on a quiet computer differ by less than 5 % in memory, disk and processor seconds, on every system. For time, one quiet system is enough; Linux and the Mac have it. On Windows time varies more: never judge by it alone. Single runs lie further apart than the medians: on the quiet Mac up to 8.3 % within one measurement for the memory of the long film, and once 11.9 % for the time of the 3D world. **Compare medians, never single runs.**

Two measurements in a row, 25 numbers each (five films, five numbers), 26 December 2026:

| Computer | Under 5 % apart | Over |
|---|---|---|
| GitHub's Linux, 4 processors, quiet, v0.9.35 | 25 of 25, at most 1.5 % | |
| GitHub's Windows, 4 processors, quiet, v0.9.35 | 23 of 25 | time of the words (7.4 %) and of the clip (6.4 %) |
| Apple M1 Max, quiet (load under 2 at the start), 140 W charger, v0.9.36, four measurements | 25 of 25 in each of the six pairs, at most 4.1 % (memory of the long film); processor seconds 0.6 %, time 1.0 % | |
| Apple M1 Max with other work on it (load 17 to 26 on 10 processors), v0.9.36 | 20 of 25 | processor seconds up to 8.6 %, time up to 23 % |

- Memory and disk stayed under 4 % everywhere, also on the busy Mac. Disk was the same to the last digit shown.
- One day later, on another GitHub Linux machine, two measurements of v0.9.35 gave 400 and 378 MB for the words, 5.5 % apart. So the table for a release (`tools/release_table.py`) calls memory "same" up to 7 %, processor seconds and time up to 5 % (time on Windows 10 %) and disk up to 1 %.
- Processor seconds are not steady on a busy Mac. A likely reason, not checked: its fast and slow cores need a different time for the same work.
- Single runs vary more than medians: memory of the words and of the long film by up to 14 % on the Mac, because it depends on how many frames wait for the encoder at one moment (a guess). Do not judge by one run.
- The output says for each program whether the graphics chip or the processor drew the 3D film, and warns when that was not the same everywhere: such numbers cannot be compared. Each program remembers a stopped chip in a folder of its own, so one cannot slow the other.
- `--against` refuses other films, cores or processors. Another ffmpeg or system version gives a warning.
- "Charging" is not enough power. An 8 W charger let a laptop's battery fall under load. The command names the watts of the charger on macOS and warns when the battery falls while it measures.

## Not proven

Apart from the table of `measure.py`, all figures are from one Apple computer. Other graphics chips were not timed.
