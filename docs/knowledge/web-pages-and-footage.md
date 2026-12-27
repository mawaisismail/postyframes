# Films from web pages, recordings and talking clips

## Web page to film

`postyframes start page.html` (or an address) writes a first draft. It runs no page script.

**What can be read without a browser** (share of pages, [HTTP Archive Web Almanac](https://almanac.httparchive.org/en/2024/structured-data) 2022 to 2025): title 98.6%, meta description 67%, h1 71% ([SEO chapter](https://almanac.httparchive.org/en/2025/seo)), og:image 48%, inline or linked SVG 52%, JSON-LD on 43% of home pages, product price markup under 1%. Each can mislead: "Home" as a title, a generic social card, stale data, icons taken for a logo. Pages built by script may have almost no words before rendering.

**What we learned**

- It is a first draft, not a finished film. Blind scores (AI judges as viewer and business owner, stills, no sound) on real pages ran from 2 to 8 out of 10; a film one would post needs 7.
- Test on real pages nobody tuned for. Pages written by the same agent hid the faults: our own marks said "six better, none worse", real pages said worse.
- Faults that recur: sentences cut in the middle, dates and version numbers split, menu links or "Home" as headlines, old news, newsletter lines and side notes as the opening, broken letters from a wrongly declared encoding, a sign no font has, the wrong button at the close, a claim the page does not make.
- Judges' latest round before this note (10 pages, v0.9.31 against a newer branch): viewer mean 5.0 to 5.9, owner 5.0 to 5.8, on the nine pages with two films.
- Some sites refuse programs. Respect that.

**Open:** pages that live from words alone; still scenes; a close that differs from card to card without repeating the opening; leftovers and past dates.

**Opinion, no study found:** promise with the product visible, two or three reasons, one proof, name and button. Vendor advice: the point within 3 s ([TikTok](https://ads.tiktok.com/help/article/creative-best-practices)).

## Screen recordings: telling an agent what happens

Pixels can give when, where, how long still and roughly what kind of change. They do not give clicks, and show the pointer only when it moves.

- Still or changed: luminance similarity above 0.95 over 5 frames ([GIFdroid](https://arxiv.org/pdf/2112.04128), read).
- Compression noise on one recording was about 1 grey level (99th percentile). Line-sized changes were found about 94% of the time, single characters 19% ([one author's measurements](https://github.com/smormah/vsift/pull/477), summary).
- Plain pixel difference and film shot detectors are imprecise on app screens ([paper](https://arxiv.org/pdf/2604.19905), summary).
- FFmpeg's [freezedetect](https://raw.githubusercontent.com/FFmpeg/FFmpeg/master/libavfilter/vf_freezedetect.c) helps with pauses; default block thresholds would hide typing.
- We found no published error rate for the whole job, so measure your own.

## Talking clips for social video

- Shorten pauses, never to zero: keep 0.2 to 0.5 s around speech, or word ends get cut ([auto-editor](https://auto-editor.com/ref/options), [user report](https://github.com/WyattBlue/auto-editor/issues/582)).
- Cut at the quietest point and fade 5 to 20 ms.
- Zoom 8 to 15% on some cuts, not all. Editing guides only, mostly vendors; no standard.
- Captions and safe areas: see [text-layout-languages.md](text-layout-languages.md).
- A `<video>` with sound was once silent unless given a volume, without a warning. Check the rendered file has sound.

## Where a face is

`src/face.rs` finds faces in clips and photos, `src/veil.rs` says what covers them. It knows only where, never who.

- **Model:** BlazeFace "full range" by Google, Apache 2.0 ([model card](https://storage.googleapis.com/mediapipe-assets/MediaPipe%20BlazeFace%20Model%20Card%20(Full%20Range).pdf)). Google writes that it was trained on "consented images of people"; the pictures are not public, so nobody outside can check it.
- **Left out:** YuNet is MIT, but was trained on WIDER FACE, whose terms are CC BY-NC-ND. We used it only to compare.
- **8 bits are enough:** on 279 NASA pictures YuNet marked 351 larger faces. BlazeFace found 333 of them with 16-bit and 333 with 8-bit weights. YuNet is no truth: some of its marks were a knee or a reflection.
- **Missed:** faces upside down, bowed heads with a mask, heads seen far from the side, some small faces in groups.
- **Our network is the same:** 581 of 589 boxes agree with Google's own runner (LiteRT) on those pictures, and both find 333 faces.
- **Large faces need a second limit.** One thin line of words over the eyes hides less than 15% of a close-up. So 12% of the middle of a face is enough too.
- **In real interviews** (six NASA clips of 16 s, looked at four times a second): 451 of 453 faces found, two false boxes of one look each. One was a hand, one a cloud with bubbles.
- **Take the picture that stands at the time you name.** ffmpeg's `fps=4:round=down` gives the last picture of each quarter second, so just before a cut we saw the face from after it. `round=up` is right.
- **Blended words count by their colour.** `screen` with white, `multiply` with dark and `difference` with a light colour show on a face; black in `screen` and white in `multiply` do not. Blended panels and lights stay silent: they are mostly light, not a cover. On 212 portrait films with the words beside the faces this brought no wrong warning, in `screen` or `multiply`, nor with the photo at `opacity: 0.5` or `0.35`.
- **A clip is read in groups of 32 pictures.** All pictures of a 10 minute clip at once would be about 1.7 GB (four a second, 640x360).
- **How a cover is measured:** what lies above the clip is drawn alone, in the window of the face. So a see-through veil counts by what it really hides. Words count with the box of their letters.

## Not proven

- Everything under recordings and talking clips is from reading, not from our own measurements.
- Whether a warning about a covered face helps viewers. It rests on our own judgement, not on a comparison.
