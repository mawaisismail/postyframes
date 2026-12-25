# Text, layout and languages

## Readability

- Blind judges named most often: words cut at the edge or hugging it, labels hidden behind shapes of the same drawing, small closing lines, near-empty frames, type running edge to edge.
- Two warnings follow the marks: largest words in the first second under 12% of the short side (first-second mark 6.21 against about 7.0), and largest words at the close under 16% (close mark 6.8 against 7.4). 36 films, AI judges.
- Silent reading averages 238 words a minute ([Brysbaert 2019](https://www.gwern.net/doc/psychology/linguistics/2019-brysbaert.pdf), summary). On moving pictures, allow more: about 7 words a scene, 2 to 4 s each (opinion).
- Rival films in our tests brought headlines in word by word (21 of 21 sampled, ours 2) and put soft light or texture behind the subject far more often. Word-by-word entry went with +0.5 in marks; this is a correlation inside one reader's sample.
- Inter is drawn without its optical size axis, so it runs wider than in a browser with optical sizing on. Changing this would reflow old films.

## Safe areas on 1080x1920

These are **ad** specifications; we found no platform figure for ordinary posts. Margins top / bottom / left / right, read 23 December 2026:

| Surface | Margins (px) | Source |
|---|---|---|
| TikTok in-feed ad | 240 / 660 / 120 / 120 | [TikTok help](https://ads.tiktok.com/help/article/tiktok-auction-in-feed-ads) |
| YouTube Shorts ad | 288 / 672 / 48 / 192 | [safe zone file](https://services.google.com/fh/files/misc/universalsafezones-youtube.pdf) |
| Instagram and Facebook Reels ad | 14% / 35% / 6% / 6% | Meta Ads Guide |

A bottom margin of 672 px covers all of them. Side margins differ: YouTube needs 192 px on the right, TikTok 120 px on each side.

## Captions

- Short vertical clips: 3 to 5 words a screen, one line, two at most, spoken word in one accent colour. These are habits of tools, not studies.
- Full sentences (film subtitle rules): at most 42 characters a line, two lines, 0.83 to 7 s ([Netflix guide](https://partnerhelp.netflixstudios.com/hc/en-us/articles/217350977)).

| Language | Characters per line | Characters a second, adult |
|---|---|---|
| Japanese | 13 full width | 4 |
| Chinese simplified | 16 | 9 |
| Korean | 16 | 12 |
| Arabic | 42 | 20 |
| Hindi | 42 | 22 |
| Urdu | none found | none found |

Netflix per-language timed text guides; they are for film, not short vertical clips.

## Line breaking and scripts

- Japanese: a line never starts with closing brackets, punctuation, the long vowel mark or small kana, and never ends with an opening bracket ([JLREQ](https://www.w3.org/TR/jlreq/)). Chinese is similar ([CLREQ](https://www.w3.org/TR/clreq/)).
- Korean: by word or by character, the writer chooses ([KLREQ](https://www.w3.org/TR/klreq/)); on the web `word-break: keep-all` gives words.
- Arabic and Urdu: never pull joined letters apart, no letter-by-letter animation; direction of a mixed line comes from the first strong letter unless set ([UAX 9](https://www.unicode.org/reports/tr9/)).
- No standard we read gives a line height per script.
- Noto fonts are under SIL OFL 1.1 ([google/fonts](https://github.com/google/fonts/tree/main/ofl)); CJK files are 10 to 18 MB each.

## Gaps found by reading the code (not rendered)

1. Only Latin fonts are packed; other scripts depend on the machine's fonts, so a server may show an error or draw differently.
2. Headline line height and letter spacing are tuned for Latin.
3. Korean can break inside a word.
4. Mixed right-to-left lines that start with a Latin name may order wrongly: base direction is not passed to the layout.
5. Japanese and Chinese caption pieces can start with a forbidden character.
6. Reading time was once counted by spaces, so Chinese text passed too fast.

Some of these may be fixed by now.

## Open

- Render ten sentences per language and have native readers judge them. Nothing is proven on screen.
- A tested line height for Devanagari and Nastaliq.
