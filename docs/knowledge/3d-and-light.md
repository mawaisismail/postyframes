# 3D and light

## What we know

- **Faults that judges and our own looking find most** (42 of our 3D films, one reader, 16 frames each): subject cut by the frame, words and things running into each other, shapes that do not read as what they are (balls for steam, a wedge for light), too dark or same tone as the background, things floating, small subject, things passing through each other, no sense of place. At that time `check` named 26 of 127 such faults; it was good at words over shapes, cut objects and small objects.
- **What made films look bare** (60 judged films): films with a real surface under the subject were called bare in 19% of judgements against 39% without; with a ready object 13% against 32%. These are differences, not proof of cause. Scenery alone did not help.
- **A full product scene** (from photography and game-art advice, opinion mixed with sources): three layers (front soft, subject, back), one main thing, few props in odd groups, farther things lighter and lower in contrast, rim or back light to part the subject from the back. [Composition](https://www.squareshot.com/post/7-creative-product-photography-composition-ideas-for-2026/), [hero and background assets](https://nhance-school.com/tools/glossary/hero-vs-background-assets), [clutter](https://web.mit.edu/rruth/www/Papers/RosenholtzEtAlCHI2005Clutter.pdf).
- **Shaped light** (window, blinds, leaves): soft edge width = source width x (pattern to surface distance) / (lamp to pattern distance). The sun is about 0.53 degrees wide, so about 9 mm of soft edge per metre. Key light 30 to 45 degrees to the side and up. No source gave a usual patch-to-surround brightness; start at 2:1 to 4:1. [Cucoloris](https://en.wikipedia.org/wiki/Cucoloris), [lighting ratio](https://en.wikipedia.org/wiki/Lighting_ratio) (both summaries).
- **Steam, smoke, flour.** Low-poly half-transparent spheres read as balls; judges said so. Better, by method (costs are estimates): a single noise-worn plume on a curved card for steam; 30 to 150 noise-worn flat cards plus grains for flour and dust; thin twisting ribbons for quiet wisps. All can be exact functions of time. A check could look for separate islands, round blobs, flat fill and a column that does not widen.
- **Space.** Evaluate 3D noise on the view direction, never on picture or latitude coordinates, so there is no seam. Layered and warped noise for gas ([article](https://iquilezles.org/articles/warp/), take the idea, not the code), a second noise as dark dust. Open code to read: [nebulous-fabulous](https://github.com/smcameron/nebulous-fabulous) (CC0), [space-3d](https://github.com/matusnovak/space-3d) (Unlicense), [webgl-noise](https://github.com/stegu/webgl-noise) (MIT).
- **User shaders.** A film must stay fast on machines without a supported graphics chip. A proposal, not a decision: ready words (gradient, nebula, clouds, aurora); then a small "paint" formula with no loops that compiles to both paths; raw WGSL only if real films still need it.
- **Cheaper shading** (web reading): shade no covered pixel (order of opaque, discard, see-through matters on Apple chips, [WWDC](https://developer.apple.com/videos/play/wwdc2020/10602/)); skip shadow filtering where a min/max map already answers ([GPU Gems 2](https://developer.nvidia.com/gpugems/gpugems2/part-ii-shading-lighting-and-shadows/chapter-17-efficient-soft-edged-shadows-using)); fewer shadow reads by bilinear compare ([Castaño](https://www.ludicon.com/castano/blog/articles/shadow-mapping-summary-part-1/)). Half precision changes pictures and needs a look.

## Objects and models: licences

Read the licence of each model on its own page. Commercial use and passing on the files must both be allowed.

- [Poly Haven](https://polyhaven.com/license): CC0, may be fetched by a program with your own user agent. One live animal (a rat, probably without a skeleton).
- [Khronos glTF samples](https://github.com/KhronosGroup/glTF-Sample-Assets): licence per model; some carry trademarks.
- [MakeHuman](https://static.makehumancommunity.org/about/license.html): core assets CC0. Whether exported people are too was not confirmed.
- Sketchfab: a public search API gives the licence per item; downloads need a signed-in account. A CC label on a model ripped from a game is worth nothing.
- **Animals:** no usable rigged set found. The one that passed on look and origin: a CC0 [carp scan](https://sketchfab.com/3d-models/none-c79dcd2ce7074bac9ce3cb0c11eccb6b). Others looked good but their authorship is not shown. A commissioned set would need one style, glTF, a skeleton, named loops (idle, walk or swim or fly), and written rights to pass the files on, stating they are original, not ripped and not generated.

## Not proven

- Every cost figure for steam and every "toy-like" cause is an estimate or one reader's view.
- Real NVIDIA, AMD and Intel chips were untested at the time of writing ([issue 19](https://github.com/xhusnain/postyframes/issues/19)).

## Open

- A warning for tone (subject against what is behind), for floating things and for things inside each other.
- True sizes per ready object, so drafts keep proportion.
- Lamps and fires that light their surroundings.
