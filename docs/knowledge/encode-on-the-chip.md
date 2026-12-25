# Encoding video on the graphics chip: measured, not built

Asked in [#107](https://github.com/xhusnain/postyframes/issues/107), built and measured by mawaisismail in [#116](https://github.com/xhusnain/postyframes/pull/116). All of it is **measured** on one computer, on 25 December 2026.

**The answer:** on this chip no film is ready sooner, and files with clean gradients are 2.4 to 4.4 times as large. The option was left out. The working code stays in the branch [`feature/chip-encoder`](https://github.com/mawaisismail/postyframes/tree/feature/chip-encoder), for whoever has a chip that does better.

## Whole films

Apple M1 Max with 10 cores, macOS 27.2.1, ffmpeg 9.1, `h264_videotoolbox` against today's x264, `PF_CORES=3`. In turns after one warm-up, 5 rounds, medians. The computer was not idle: load 5 to 10 at the start of each run. Clock seconds / processor seconds, size of the file:

| Film | Processor (x264) | Chip, `-q:v 75` | Chip, `-q:v 90` |
|---|---|---|---|
| `release-notes`, 12 s | 4.5 / 13.9, 2.3 MB | 5.6 / 10.2, 2.5 MB | 5.9 / 10.9, 5.4 MB |
| `kite`, 10 s | 2.5 / 12.7, 3.7 MB | 3.5 / 8.3, 2.9 MB | 3.8 / 8.4, 16.2 MB |
| `article-highlight`, 11.8 s | 11.6 / 38.7, 5.7 MB | 12.7 / 32.8, 9.5 MB | 12.6 / 33.2, 21.0 MB |
| `product-demo-3d`, 12.8 s | 19.0 / 59.4, 7.4 MB | 19.2 / 47.8, 4.9 MB | 19.2 / 48.3, 19.9 MB |

Settings: `libx264 -preset veryfast -crf 16 -x264-params rc-lookahead=3:sync-lookahead=0:sliced-threads=1:chroma-qp-offset=-4 -threads 3` against `h264_videotoolbox -q:v N -profile:v high -g 30 -bf 2`, both `yuv420p`, BT.709, in pieces of one second.

At 90 the chip saves 14 to 33% of the processor time and takes 1 to 52% more clock time.

## Picture

SSIM / VMAF, then the share of flat blocks in frame 75 (frame 15 for the gradient):

| Film | Processor (x264) | Chip, `-q:v 75` | Chip, `-q:v 90` |
|---|---|---|---|
| `release-notes` | .9988 / 97.5, 9% | .9986 / 97.9, 50% | .9994 / 98.4, 5% |
| `kite` | .9942 / 96.8, 70% | .9937 / 97.8, 93% | .9955 / 98.4, 9% |
| `article-highlight` | .9980 / 97.0, 3% | .9989 / 98.1, 6% | .9997 / 98.7, 0% |
| `product-demo-3d` | .9961 / 96.9, 15% | .9953 / 97.4, 53% | .9976 / 98.5, 1% |
| A soft dark gradient | 6% | 81% | 2% |

**SSIM and VMAF hide a fault that people see.** At 75 both are about level with x264, yet the dither of soft gradients falls into flat 16-pixel blocks. So count them: of the 16 × 16 blocks of brightness that are not one single value in a lossless render (`-crf 0`), how many are one after encoding?

## What did not help

Size against x264, then flat blocks in %, in frames 45 / 75 / 200 (frame 15 for the gradient, 45 / 75 for `article-highlight`):

| Setting | Gradient | `release-notes` | `kite` | `article-highlight` | `product-demo-3d` |
|---|---|---|---|---|---|
| x264 | 1.00; 6 | 1.00; 13/9/6 | 1.00; 2/70/77 | 1.00; 3/2 | 1.00; 15/15/12 |
| `-q:v 80` | 1.12; 60 | 1.17; 56/41/34 | 0.92; 49/93/93 | 1.92; 6/4 | 0.81; 40/47/44 |
| `-q:v 82` | 1.60; 60 | 1.33; 55/41/34 | 1.02; 46/92/93 | 2.09; 6/5 | 0.95; 32/42/41 |
| `-q:v 85` | 2.14; 22 | 1.57; 35/24/19 | 1.42; 23/74/80 | 2.51; 2/0 | 1.34; 28/19/20 |
| `-q:v 88` | 3.95; 20 | 2.06; 32/21/15 | 2.29; 5/23/7 | 3.07; 3/0 | 1.89; 27/27/26 |
| 88, `-qmin 14` | 2.38; 22 | 1.67; 35/24/19 | 1.62; 14/54/61 | 2.68; 2/0 | 1.45; 28/19/20 |
| bit rate of x264 | 0.52; 86 | 0.87; 57/57/35 | 0.81; 50/92/91 | 0.98; 5/4 | 0.84; 40/55/27 |
| 1.5 times that | 0.55; 78 | 1.12; 57/43/29 | 1.14; 50/77/29 | 1.37; 6/4 | 1.21; 32/40/9 |
| the same, `-spatial_aq 0` | 0.37; 80 | 0.88; 71/58/35 | 0.74; 72/93/85 | 1.18; 7/6 | 0.83; 43/54/26 |
| the same, `-qmax 22` | 1.67; 54 | 1.54; 37/26/21 | 1.30; 23/74/80 | 2.29; 3/1 | 1.23; 28/34/20 |
| the same, `-qmax 18` | 3.03; 24 | 2.15; 16/8/6 | 2.91; 3/16/1 | 3.03; 1/0 | 2.00; 13/18/4 |

- No setting kept the gradients clean in all of them at up to 1.5 times the size of x264.
- `-spatial_aq 1` gives the same as leaving it out.
- Each of these was encoded once and in one go, and not timed. In pieces of one second the files came out 7 to 21% larger (measured at 75).

## Traps

- The same film gave 2,276,755 and 2,224,466 bytes of video in two runs: the chip does not write the same bytes twice.
- ffmpeg 9 converts the colours of untagged raw frames when the output asks for BT.709. The branch encodes six frames, decodes them and compares them before it trusts a chip; that caught it. It does not see lost dither.
- Finished seconds of two encoders must never share a name, and several machines (`--part`) may each choose another encoder.

- `-bf 2` made the files 8% and 17% smaller than `-bf 0` at 75, in two films, at nearly the same scores.
- A chip that hangs in the middle of a film without an error is not handled in the branch.

## Not measured

NVENC, Quick Sync, AMF and VA-API, other Apple chips, Linux and Windows. The branch tries these encoders at run time, but nobody has run them.

## When to look again

When a chip finishes whole films sooner than x264, at a size near today's, with the gradients intact. Begin with the branch, and use the same three measures: clock time of whole films, size, flat blocks.
