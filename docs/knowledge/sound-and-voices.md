# Sound and voices

## Numbers to build on

- **Sync:** sound noticed when more than about 45 ms early or 125 ms late; accepted to +90 / -185 ms. Keep it never more than a frame early. [ITU-R BT.1359](https://www.itu.int/dms_pubrec/itu-r/rec/bt/R-REC-BT.1359-1-199811-I!!PDF-E.pdf)
- **Loudness, sharpness and roughness** need a fixed playback level first (for example full scale = 94 dB, our choice). [ECMA-418-2](https://ecma-international.org/wp-content/uploads/ECMA-418-2_4th_edition_june_2025.pdf)
- **Annoyance** of machine sounds follows sharpness first, then loudness ([study](https://books.publisso.de/en/journals/zaud/volume7/zaud000073), 30 listeners).
- **A good product sound** is one clean event weighted low ([Parizet 2008](https://www.lib.ipran.ru/upload/papers/paper_13584844.pdf), car doors, 40 listeners).
- **Material is decay per frequency:** high partials die first. Promise only two groups: steel or glass against wood or plexiglass ([Giordano and McAdams](https://brungio.github.io/BLG_SMC_2006_JASA.pdf)).
- **Room:** exponential decay, longest between 200 and 2,000 Hz ([Traer and McDermott](https://mcdermottlab.mit.edu/papers/Traer_McDermott_2016_reverberation.pdf)).
- **Synthetic effects** give themselves away in everyday actions; listeners ask for more low end, a stronger first hit, layers and room ([preprint 2026](https://arxiv.org/pdf/2605.31082), small).
- **Narration** at least 10 LU above the rest, 15 for older viewers (our rule, from [Resti 2023](https://arxiv.org/pdf/2305.19100), 20 listeners).
- **Music under an effect:** we found no professional figure. On one scene, turning piano down 6 dB was not enough to make a door audible and 12 dB was. Proposal, not built: lower music just enough for the marked sound to stand 6 dB over it, at most 12 dB, down in 0.15 s, back in 0.6 s. Voices never go down.
- **Tyres on a road** peak near 1 kHz on asphalt; paving adds much low sound and about 5 to 6 dB(A), and cobbles are loudest and roughest. Sources: the CNOSSOS-EU noise tables (Directive (EU) 2015/996) and Forum Acusticum 2023, paper 825.

## Music licences

A reading of public pages, not legal advice. Of 29 pieces from one public-domain collection site (closed in 2025): 12 are proven CC0 by the composer's own statement; for 4 the composer's own pages ask for a credit; 13 are only claimed CC0 by the collection. An archive mirror of the collection carries no licence field and proves nothing. Lessons: check the composer's page, keep the licence text beside the film, and take only pieces whose uploader is the composer. A platform may still flag a CC0 piece by mistake.

## Voices

- [Pocket TTS](https://huggingface.co/kyutai/tts-voices) covers several languages without an account or graphics chip. Some of its ready voices come from non-commercial collections; leave those out, and check the licence per voice. Some need a credit.
- The English voice model we use does not document where each voice comes from.
- A long install path broke the English voice once (162 characters failed, 64 worked; limit not measured).
- The first voice setup downloads gigabytes and once took 37 minutes on a slow line and failed. Fetch before the machine loses network: `postyframes fetch voice`.

## Checking by ear without ears

The engine reports loudness, true peak, silence, each effect with its time, and whether words can be heard back by speech recognition. Ideas not built: one sound verdict line inside `check`; share of entrances that land on a beat.

## Not proven

- No person listened in any of our blind tests.
- Automatic sound from movement gives more cues on the beat, but was only measured, not judged.
- A found fault: `captions` and `hear` can lose the last word when speech stops at the very end of a file.

## Open

- A free voice with clear origin for Hindi and Urdu, and an Arabic speaker who judges the two Arabic ones.
- One loudness meter for render and `hear` (planned).
