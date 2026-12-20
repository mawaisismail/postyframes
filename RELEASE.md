The check now sees inside drawings, and Lottie files draw much closer to the original.

- **Words inside an `<svg>` are checked.** Films drawn as one large SVG used to pass with nothing found. Now two words on top of each other and a word cut by the edge are errors, words that pass through each other and type that is too small are warnings, and `postyframes facts` lists every word in a drawing with its place and size.
- **Empty frames are measured.** A film that uses under 40% of the frame gets a warning. On 90 judged films, the fuller film of a pair got the higher mark for use of the frame three times out of four.
- **Lottie.** Tested against the reference player on 144 public test files: 112 now draw the same and 7 nearly the same. New: words (drawn in the film's font), masks that cut out or are turned inside out, layer blend modes, gradient opacity, rounded stars and polygons, hidden items, and files that leave out fields. Still not drawn: words that move letter by letter, 3D, blur effects, expressions.
- **Render on several machines.** `.github/workflows/parts.yml` draws one film on three runners with `--part` and joins the parts without drawing a frame again.
