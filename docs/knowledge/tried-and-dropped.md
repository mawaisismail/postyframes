# Tried and dropped

All blind figures on this page: films by AI makers (Claude Sonnet), marked 1 to 10 on seven points by two AI judges (Opus and Sonnet) who did not know the tool. No person judged, no film was judged by ear. See [tests.md](tests.md). Most samples are small and all are dated December 2026.

## Where we lost against other tools

We compare our films blind with films from other tools for the same brief. In the first 3D rounds (up to v0.9.21) ours came last or close to it. In the flat rounds we lost some, tied some and led in a few. Later rounds were closer, with small leads that prove little: two makers with the same tool already differ by about 0.6 points.

What the judges said again and again about our losing films: flat, plain or toy-like pictures. The causes were mostly simple objects, weak light and too little movement at the start. We leave the figures of other tools out, because the tests were small and only AI judged.

## Checks that gave no signal

Each was counted on our judged films and not added, or removed.

| Idea | What we found |
|---|---|
| `rhythm`: measures of sameness, pauses and pace | On 306 films no number followed the motion mark usefully |
| Warning for a drawn shape cut by the frame edge | 72 films: flagged 7.04, clean 7.00; judges named cropping equally often |
| Warning for words crossing the edge of a shape behind them | 36 films: flagged ones scored slightly higher |
| Warning for a faint drawing (low contrast area) | 108 films: correlation 0.04 and -0.07 |
| Warning for lines wider than 86% of the frame | 36 of 48 films have one and do not score lower |
| Warning when other things move while a line is read | 110 films: the sign came out the wrong way |
| A question about pictures and videos cut at the left or right by a box with `overflow: hidden` | 296 older films and drafts, not judged for this; counted by a script from `facts` and the styles, so close but not exact: 12 have such a cut at rest and none looked like a mistake. 10 are cut on both sides, nearly all photos cropped to fill their frame; one is a zoom into a recording, one loses 4% of a photo. Build it only with a real film that has the fault, and then for one side only, from 5%. Real words cut by a box are named already (`cut-text`) |
| A question about pictures and videos cut at the bottom or top edge of the film | 194 older films with pictures, not judged for this: 22 have a picture that rests cut at the bottom, 20 of them versions of the same few web page films. A screen of a web page runs out at the bottom on purpose. `check` asks only about cuts at the left and right, where lines of words end in the middle: 2 of the 194 |
| A word-break check | Could not tell a broken word from two words like "Free/entry" |

## Changes that did not raise marks

| Change | Result |
|---|---|
| Stricter checks on words inside drawings (after round 15) | 6.23 to 6.50 against 6.95 before; the makers used more tokens and time |
| New guide advice on movement (round 14c) | Judges disagreed; no proven gain |
| Ready parts and `<ending>` offered to makers | Makers often did not use them |
| Scenery added to 3D product scenes | No help by itself (6 films only) |
| Particles and glow (first try) | The round scored lower: makers darkened bright briefs to satisfy a readability check. The advice was changed to move or recolour the words |
| Automatic camera, sea, spotlight (round 28) | The gap to the best film of the round grew; simple objects cost the points |

## Built or tried, then dropped

| What | Why |
|---|---|
| 4x4 pixel blocks across a 3D object's triangles | 5% faster, visible edge changes |
| Photo with lettering never opens a web film | 72 pages: changed 3 openings, one better, two worse, and missed its own target picture |
| Second picture beside a claim on web films | Helps 3 of 45 pages (counted by a script, not run in the engine) |
| New close for web films | Lost a blind round (viewer 2 won, 6 lost, 4 equal): it repeated the opening photo |
| A first set of web-film cures | Real pages: judges 5.25 to 4.6 and 6.2 to 5.8, though our own pages had looked better |
| Encoder with one thread and no slices | Slower in all 12 test films |
| Not redoing unchanged shadows; keeping still triangles on the graphics chip; projecting on the chip | Measured or estimated gains of 0.6 to 3%, under the bar; some would change pictures |
| Compiling H.264 source into the program | Not done, for licensing reasons |

## Looked at and not used

- A single-photo-to-3D research model: its model licence allows research only.
- A video-understanding model (JEPA) as a fault finder, judged on paper only: it is weak on collisions, and exact numbers from `motion` do the job. What would reopen it is in [open-questions.md](open-questions.md).
