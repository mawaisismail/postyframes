# Movement

## What we know

- **Live pictures go with better motion marks** (measured, AI judges). Between two films of one tool on one brief, the one with clearly more quarter seconds of change got +0.26 on motion flat (54 pairs) and +0.48 in 3D (44 pairs). Bigger scene changes did not help. The judges see about four pictures a second, so fine easing is invisible to them.
- **Holding a scene.** On 300 films of ours, the share of still time went slightly with a lower motion mark (r about -0.2, weak). A still second before the close showed no cost. Pooling flat and 3D films gave a false picture; keep them apart.
- **The fault is not still words.** Words should stand. The fault is that nothing meaningful happens after the entrance. Five devices, chosen by what the scene says: mark one word; items arrive one by one; count or fill a figure; the drawn thing does its job; the thing turns into the next scene's thing. Rule of thumb (opinion): no more than 2 s without one new thing that the words are about, except on the closing card.
- **What others do in short business films** is thinly documented: of 12 pages found, only 2 gave usable timings from the maker. Treat any "industry pattern" as a lead to test.
- **Exploded views** ([Li et al. 2008](http://vis-ucb-maneesh.stanford.edu/papers/exview3D/exview3D-SIG08.pdf), read): parts move only where nothing blocks them, along few axes, outer parts first, closing in reverse, never parallel to the view; wrapping parts are cut open. From bounding boxes one can estimate the axis, blocking and order, but hooked or hollow parts give false locks. For assembly instructions, readers preferred steps over one exploded picture ([Agrawala 2003](https://graphics.stanford.edu/papers/assembly_instructions/assembly.pdf)). Suggested timing (opinion): 0.6 to 1.2 s per stage, hold open at least 2 s plus 0.4 s per label, at most 6 labels.
- **Lines that grow and things that travel in 3D.** Users of other 3D tools report: head and line tip apart, uneven speed, sudden roll, long lines running faster than short ones. Measure progress by arc length for both line and traveller, and carry the side vector along the curve. [three.js thread](https://discourse.threejs.org/t/how-to-animate-a-tubegeometry/3639), [Blender thread](https://blenderartists.org/t/path-animation-vs-bevel-end-animation/593449).
- **Physics engine** (reading, little tested): solve a whole rope together each small step ([Small Steps 2019](https://mmacklin.com/smallsteps.pdf)); for goals, scan coarsely, then narrow; never halve blindly, because contacts make results jump.
- **Walking** (checked facts): arms follow step frequency only at very slow walking (0.3 to 0.7 m/s) and stride frequency from 0.8 m/s ([Wagenaar](https://pubmed.ncbi.nlm.nih.gov/10831760/), summary); arm swing lowers the body's turning about the vertical, and holding the arms costs about 12% more energy ([Collins](https://pmc.ncbi.nlm.nih.gov/articles/PMC2817299)); the body's centre moves about 7 cm sideways at 0.7 m/s and 4 cm at 1.6 m/s ([Orendurff](https://pubmed.ncbi.nlm.nih.gov/15685471/), abstract); total pelvis tilt is about 7 degrees; a soft landing from about 40 cm lowers the body roughly the drop height, a stiff one about half ([You and Huang](https://jhk.termedia.pl/pdf-158735-84994)).

## Not proven

- All links between movement and marks are correlations from AI judges. What people see in motion is untested here.
- The exploded-view timings need a test render.

## Open

- A handover that keeps its speed across a cut.
- `motion` saying what a cut carries over.
- Blocking solved from real geometry rather than boxes.
