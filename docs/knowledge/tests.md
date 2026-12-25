# Tests

## Blind film rounds

- A fresh brief of six short films. Each tool gets one or two makers (Claude Sonnet) with a fixed prompt. Films are shuffled; two judges (Claude Opus and Sonnet) see frame sheets and short bursts, not the tool, and mark 1 to 10: first second, readable words, use of the frame, design, motion, close, fit to the brief.
- Judges are AI. No person, no sound, no real watching in motion.

## How far results reach

| Source of noise | Size seen |
|---|---|
| Two judge runs on the same films | about 0.4 |
| Two makers with the same tool | about 0.3 to 0.6 |
| One round with a different brief | can move a tool by 0.5 or more |

So one round cannot prove a small gain. Use two makers at least, keep rival films fixed when testing one change, and compare inside one judge run only.

## Rules that saved us from false wins

- Write the rule for "keep or drop" before opening any score.
- Freeze your own yes/no notes (checksum) before reading judges' files.
- Test a new warning on already judged films before adding it: does it follow the marks, and does it fire falsely?
- For web drafts, use real pages the builder did not see.
- Keep test sets away from whoever tunes the feature.
- Pooling unlike films (flat and 3D) can invent a correlation.
- Re-scored old films get different marks; read the gap, not the level.
- A rival set made without its normal starter is not fair; make it again.

## Testing the engine

- A test that needs exact numbers from another encoder, a fixed time limit under load, or one operating system's address spelling fails for the wrong reason.
- Under heavy load one `ps` call took up to 47 s, and process tests looked too late. Find the cause of a flaky test before raising a limit.
- Run old films through a new version and compare pictures and warnings (182 films, 546 pictures in the last release check).
- Browser comparison is a useful oracle for CSS: soft shadows of ours end slightly earlier than headless Chrome's.
- Content rules such as `content: "("` in `::before` once stopped the style reader with a misleading error.

## Testing names of drawn things

Show a cut-out picture, words removed, to a viewer that knows nothing and ask what it is. A weak stand-in (a built-in image classifier, 40 pictures) named 0 of 20 objects that judges had misread and 8 of 20 that nobody faulted. A run with a language model as viewer was prepared but is not reported here.
