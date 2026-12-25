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

## Not proven

- Everything under recordings and talking clips is from reading, not from our own measurements.
- Face detection to keep words off a speaker was studied but not built; model licences and training data would need a legal look.
