# Cutting a person out of a clip

**In short:** we recommend **Longpipe `xl`** (MIT, 29 MB): about 0.1 s for a picture on two processor threads, and it runs in pure Rust. It is clean on a person who talks to the camera and makes visible mistakes on a person who walks through a busy street. BiRefNet keeps more hair but needs about 8 s and 6 to 7 GB. The maintainer [chose it](https://github.com/xhusnain/postyframes/pull/168) on 25 December 2026 (UTC) as a first version for people who talk to the camera, and a small program of its own as the way to run it. The command `postyframes cutout` is written; it works for users only when the maintainer has published that small program, and says so until then.

Step 1 of [issue 111](https://github.com/xhusnain/postyframes/issues/111): which free model, before any code. State: 27 December 2026. The marks (measured, read, guess) are those of [README.md](README.md). Nothing here is legal advice.

## Usable by their licence

Code and weights both allow commercial use and passing on. We opened every licence file or model card linked here.

| Model | Code | Weights | What is known about the training data | Fetched size | Made for video? |
|---|---|---|---|---|---|
| [Longpipe](https://github.com/sb2702/longpipe) `xl` (2026) | [MIT](https://github.com/sb2702/longpipe/blob/main/LICENSE) | [MIT, a file of its own](https://huggingface.co/Longpipe/longpipe/blob/main/WEIGHTS_LICENSE) | [Listed by the author](https://longpipe.dev/docs/licensing), the clearest list we found; doubts set by set below | 29 MB, with motion 56 MB, ONNX | Yes: people only, one frame at a time, with a separate motion model |
| [BiRefNet](https://github.com/ZhengPeng7/BiRefNet) [lite-matting](https://huggingface.co/ZhengPeng7/BiRefNet_lite-matting) | [MIT](https://github.com/ZhengPeng7/BiRefNet/blob/main/LICENSE) | MIT (model card) | Named on the card. The author says some sets are [for research only, and why he thinks that does not bind users of the weights](https://github.com/ZhengPeng7/BiRefNet#commercial-use-of-the-released-weights) | 89 MB, safetensors | No, single pictures of anything |
| [BEN2](https://github.com/PramaLLC/BEN2) base | [MIT](https://github.com/PramaLLC/BEN2/blob/main/LICENSE) | [MIT](https://huggingface.co/PramaLLC/BEN2) | DIS5K, whose [terms forbid commercial use](https://github.com/xuebinqin/DIS/blob/main/DIS5K-Dataset-Terms-of-Use.pdf), and 22,000 private pictures | 223 MB, ONNX | No, single pictures of anything |
| [MODNet](https://github.com/ZHKKKe/MODNet) (2020) | [Apache 2.0](https://github.com/ZHKKKe/MODNet/blob/master/LICENSE) | Apache 2.0, said in the readme | Paper: a private matting set, Supervisely Person, 400 own clips | not fetched: the official files are pickles or lie on a file-sharing site | Partly |
| [PP-MattingV2](https://github.com/PaddlePaddle/PaddleSeg/tree/release/2.10/Matting) | [Apache 2.0](https://github.com/PaddlePaddle/PaddleSeg/blob/release/2.10/LICENSE) | same repository, no separate word | not found | 9 million values | No |
| [MediaPipe selfie](https://storage.googleapis.com/mediapipe-assets/Model%20Card%20MediaPipe%20Selfie%20Segmentation.pdf) | Apache 2.0 | Apache 2.0 (model card) | Card: includes consented pictures from a phone app | 0.25 MB | Yes, but the mask is 256 x 256 and the card says thin parts get lost: no hair |
| [SAM 2.1](https://github.com/facebookresearch/sam2), [EdgeTAM](https://github.com/facebookresearch/EdgeTAM) | [Apache 2.0](https://github.com/facebookresearch/sam2/blob/main/LICENSE), [Apache 2.0](https://github.com/facebookresearch/EdgeTAM/blob/main/LICENSE) | Apache 2.0, both said in the readme | EdgeTAM says SAM 2 also used internal sets | not fetched | Yes, they follow one thing through a clip, but need a click or box and give a hard mask, no hair |

## Well known, and not usable

| Model | Why not |
|---|---|
| [Robust Video Matting](https://github.com/PeterL1n/RobustVideoMatting/blob/master/LICENSE) | GPL 3.0. Commercial use is allowed, but it does not fit into an Apache 2.0 program, and no separate licence for the weights is given |
| [MatAnyone](https://github.com/pq-yang/MatAnyone/blob/main/LICENSE), [MatAnyone 2](https://github.com/pq-yang/MatAnyone2), [MatAnyone-E](https://github.com/Shuyun-Wang/MatAnyone-E) | S-Lab licence: non-commercial only |
| [SAM2Matting](https://github.com/FudanCVL/SAM2Matting) | Non-commercial (the file says CC BY-NC, the readme CC BY-NC-SA) |
| [VideoMaMa](https://github.com/cvlab-kaist/VideoMaMa), [VideoMaMa++](https://github.com/cvlab-kaist/VideoMaMa-PlusPlus) | Code CC BY-NC; weights of the first under the Stability AI Community License |
| [Generative Video Matting](https://github.com/aim-uofa/GVM) | BSD "for academic usage", commercial use on request |
| [Matting Anything 2](https://huggingface.co/Chenyi007/Matting-Anything-2) | The model card names no licence |
| [RMBG 2.0](https://huggingface.co/briaai/RMBG-2.0), [RMBG 3.0](https://huggingface.co/briaai/RMBG-3.0), [ZIM](https://github.com/naver-ai/ZIM/blob/main/LICENSE), [MaGGIe](https://github.com/hmchuong/MaGGIe) | CC BY-NC |
| [CorridorKey](https://github.com/nikopueringer/CorridorKey/blob/main/LICENSE) | CC BY-NC-SA with extra terms, and it needs a green screen |
| [SAM 3](https://github.com/facebookresearch/sam3/blob/main/LICENSE) | Own licence: passing on is allowed only under the same terms, with forbidden uses |
| [Sapiens2 matting](https://github.com/facebookresearch/sapiens2/blob/main/LICENSE.md) | Own licence with forbidden uses ("biometric processing" among them) and a right to audit; 1.5 billion values |
| [withoutBG v4](https://huggingface.co/withoutbg/withoutbg-openweights-onnx/blob/main/LICENSE) | Own parts Apache 2.0, but one part is under Meta's DINOv3 terms, which we did not read; about 1.5 GB, for single pictures |
| [Background Matting V2](https://github.com/PeterL1n/BackgroundMattingV2/blob/master/LICENSE) | MIT, but needs a second picture of the empty background |

Apple's Vision framework cuts out people on macOS 12 and later (read in its header). It has nothing to fetch, but it works on Macs only, so films would look different elsewhere. Not tried.

## What Longpipe was trained on, set by set (read)

**In plain words:** some training pictures come from sets whose own terms do not allow commercial use of the pictures. Nobody has settled whether that touches the finished model. So we do not say that the model is safe for every commercial use. That it is under MIT is what its author grants; it does not answer this question.

The first column follows [Longpipe's own list](https://longpipe.dev/docs/licensing); the sets behind it are ours to add.

| Data set | How it comes in | Its own terms | Doubtful |
|---|---|---|---|
| P3M-10k | named by Longpipe | [Agreement](https://jizhizili.github.io/files/p3m_dataset_agreement/P3M-10k_Dataset_Release_Agreement.pdf): MIT. The same page says that the copyright of the pictures stays with their owners, and that they come from sites with free licences | Whether MIT can cover pictures of other people |
| AISegment | named by Longpipe, as MIT | [MIT file](https://github.com/aisegmentcn/matting_human_datasets/blob/master/LICENSE) | A lot: the [readme](https://github.com/aisegmentcn/matting_human_datasets) says the pictures come from Flickr, Baidu and Taobao, and the licence file names the UK Ministry of Justice as owner, so it looks copied from another project |
| COCO | named by Longpipe, as CC BY 4.0 | [Terms](https://github.com/cocodataset/cocodataset.github.io/blob/master/dataset/termsofuse.htm): CC BY 4.0 for the annotations. The consortium does not own the pictures; Flickr's terms hold for them | The licence of each picture |
| Open Images | named by Longpipe, as CC BY 4.0 | [Google](https://storage.googleapis.com/openimages/web/factsfigures_v7.html): CC BY 4.0 for the annotations, the pictures are listed as CC BY 2.0 | Google gives no promise for the licence of a single picture |
| Pictures made with Z-Image | named by Longpipe | Longpipe says Apache 2.0; we did not open that model's licence | What that model was trained on |
| Own webcam clips | named by Longpipe | Filmed for this purpose with the consent of the people, faces blurred, not passed on (its own words) | Cannot be checked from outside |
| ImageNet-1k | not named. Longpipe starts from a published EfficientNet-Lite. Its source names the kind for `xl`: [`tf_efficientnet_lite3` from the timm library](https://github.com/sb2702/longpipe/blob/main/src/model/networks/efficientnetlite_matting_xl.ts). The [published file](https://huggingface.co/timm/tf_efficientnet_lite3.in1k) is Apache 2.0 and trained on ImageNet-1k | [Only for non-commercial research and educational purposes](https://huggingface.co/datasets/ILSVRC/imagenet-1k) | The source names the kind of network, not the file it began from. It is very likely this one |
| DIS5K | at second hand, perhaps: BiRefNet made teaching masks. Its [general models](https://github.com/ZhengPeng7/BiRefNet#model-zoo) are trained on DIS5K, its portrait and matting models are not | [Terms](https://github.com/xuebinqin/DIS/blob/main/DIS5K-Dataset-Terms-of-Use.pdf): non-commercial research or education; commercial use of the data set prohibited "even after copying, editing, processing or any operations" | Longpipe does not say which BiRefNet it used |
| BiRefNet's other sets | at second hand, which ones depends on the same answer | Not read one by one. BiRefNet's author says that some are non-commercial or for research only | Which ones |

We found no set that says in so many words that a *model* trained on it may not be used commercially. We read the terms linked here and no others. BiRefNet's author [argues](https://github.com/ZhengPeng7/BiRefNet#commercial-use-of-the-released-weights) that terms of the sets do not bind users of the finished weights; that is his opinion and, as he writes, not legal advice.

Two questions to Longpipe's author would close the largest gaps: which EfficientNet-Lite file, and which BiRefNet. [Asked](https://github.com/sb2702/longpipe/issues/13) on 26 December 2026, no answer yet.

## Measured

**Clips.** Three shots of [Tears of Steel](https://mango.blender.org/sharing/), 1920 x 800, 24 pictures a second: a man talking, close up (from 315.5 s, 96 pictures); the same man walking through a street with a moving camera (from 268 s, 96); two people, one with a ponytail (from 357 s, 48). (CC) Blender Foundation, mango.blender.org, CC BY 3.0. The people are adult professional actors. They [keep their rights to their own image](https://mango.blender.org/production/4-tb-original-4k-footage-available-as-cc-by/): technical demos are fine, advertising with them is not. No clip or picture of it is in this repository.

**Computer.** Apple M1 Max, processor only, 2 threads, low priority, while other work ran. Load is the system's one-minute figure on 10 cores.

| | Seconds a picture (median of each run) | Processor seconds | Load | Most memory | A 10 s clip of 240 pictures, calculated |
|---|---|---|---|---|---|
| Longpipe `large` (14 MB) | 0.03 to 0.05, once 0.09 | 0.05 to 0.08 | 17 to 38 | 0.2 GB | about 10 s |
| **Longpipe `xl`** | 0.09 to 0.11, once 0.19 | 0.14 to 0.19 | 19 to 37 | 0.25 GB | about 25 s |
| Longpipe `xl` with its own steadying | 0.15 to 0.25, once 0.49 | 0.27 to 0.39 | 18 to 37 | 0.4 GB | about 50 s |
| BiRefNet lite-matting (PyTorch) | 7.9 to 8.5 | 10 to 11 | 5 to 9 | 6.2 to 7.2 GB | about 33 min |
| BEN2 base (ONNX Runtime) | 13.6 to 13.7, once 39 | 26 to 32 | 8 to 35 | 6.7 GB | about 55 min |

Reading and writing the clip is not counted. Each Longpipe figure is from six runs, two for each clip; BiRefNet and BEN2 ran three and four times on fewer pictures.

**Steadiness.** For two neighbouring pictures we follow the movement of the clip itself (OpenCV, DIS flow), move the older mask along, and compare it with the newer one, in a band of about 20 pixels to each side of the outline. Pixels whose movement cannot be trusted are left out.

- *Flicker*: mean difference, in percent of full opacity. *Worst*: the worst picture. *Jumps*: share of the band that changes by more than a quarter. *Soft*: width of the half-clear edge in pixels.

| Same 24 pictures for all | Talking: flicker | worst | jumps | soft | Walking: flicker | worst | jumps | soft |
|---|---|---|---|---|---|---|---|---|
| Longpipe `xl` | 1.6 | 2.8 | 0.7 % | 6 | 6.6 | 21.7 | 8.6 % | 6 |
| with its own steadying | 1.5 | 2.6 | 0.1 % | 7 | 5.9 | 9.5 | 5.2 % | **33** |
| with our middle of three | **1.0** | 1.9 | 0.4 % | 6 | 5.8 | 21.3 | 7.5 % | 6 |
| BiRefNet | 1.3 | 1.8 | 0.0 % | 8 | 4.5 | 10.6 | 5.3 % | 7 |
| BEN2 | 1.6 | 2.3 | 0.7 % | 5 | **3.9** | 7.4 | 5.0 % | 6 |

*Our middle of three*: the older and the newer mask are moved onto the current one, and the middle value is taken wherever the picture agrees. It costs 0.13 to 0.16 s a picture in our test script.

**What the number does not show.** A mask that is wrong in the same way all the time gets a perfect mark. A blurred edge gets a better one, which is why *soft* stands beside it. In the walking shot 40 % of the edge could not be judged. The middle of three uses the same movement as the measure, which favours it. There is no true mask here, so nothing is said about correctness; for that we looked.

## Seen

We laid the results over plain yellow and looked at single moments: Longpipe at 5 of the talking shot, 13 of the walking one and 3 of the third; BiRefNet at 2, 4 and 1; BEN2 at 4, 4 and 1.

- **Hair:** Longpipe keeps a soft edge and the large locks, but single flying hairs disappear and the outline is a little rounder than the real one. BiRefNet keeps more of the flying hairs. BEN2 is crisp and loses them.
- **Walking:** Longpipe took a piece of a stone ornament, a railing post and a car light for parts of the man (pictures 63 and 64 of the shot), and left a strip of wall beside the neck. The share of the picture jumped by 1.7 points there, so a command can report it. BiRefNet and BEN2 had small ragged spots at the coat instead.
- **Longpipe's own steadying is not for us:** on the walking man it leaves a wide smear behind him. We rebuilt it from the [MIT source](https://github.com/sb2702/longpipe) with its values; its motion model saw clearly less movement than there was. It is made for people sitting in a video call.
- **Two people:** Longpipe and BiRefNet keep both, BEN2 dropped the woman in front. Longpipe also kept a robot hand.
- **Old background in the half-clear edge:** a thin dark or green line on bright yellow with every model. The colour of the edge must be cleaned.

## Running it from Rust (measured in small test programs)

| Way | Added to the program | Longpipe `xl`, a picture | Same result as ONNX Runtime? |
|---|---|---|---|
| [rten](https://github.com/robertknight/rten) 0.28 (MIT or Apache 2.0), pure Rust, all operations | 2.5 MB | 0.10 to 0.27 s, 160 MB | yes, to 0.000002 |
| rten with only the operations of this model | 1.3 MB | 0.09 to 0.18 s | yes, the same |
| the same, partly built for size | 0.95 MB | 0.18 to 0.38 s | yes, the same |
| the same, all built for size | 0.86 MB | 0.35 to 0.62 s | yes, the same |
| [tract](https://github.com/sonos/tract) 0.23 (MIT or Apache 2.0), pure Rust | 14.8 MB | 0.09 to 0.12 s, one thread, 208 MB | yes, to 0.000004 |
| Python worker through `uv`, as the voices do | nearly nothing | 0.09 to 0.19 s | it is ONNX Runtime |

The rows with few operations read a copy of the model file whose fixed parts were worked out beforehand. The published file, as it is fetched, needs about 0.1 MB more.

### Two ways, side by side

The limit is 1 MB more for the main program. Measured on the Apple chip only, with whole release builds of 0.9.35. **Estimates are marked.** The small program was a trial outside this repository.

| | Way 1: inside the main program | Way 2: a small program of its own |
|---|---|---|
| Main program grows by | **1.90 MB** (36,597,600 to 38,493,536 bytes); **1.60 MB** partly built for size. Over the limit both times | **0.18 MB**, measured later with the finished command (see below); the estimate was under 0.1 MB |
| Size of the small program | none | 1.6 MB, packed 0.8 MB. Estimate for Linux and Windows: 2 to 3.5 MB, because x64 carries code for more kinds of processor |
| Files in a release | no more | one more for each system, and its checksum known to the main program |
| To fetch at first use | the model, 29 MB | the model and about 1 MB |
| Start, with the model loaded | not measured apart | 11 ms; 0.5 s the very first time |
| Handing over a picture and taking the mask back | nothing | **1.1 ms** through pipes: 2.9 MB of colours at 1280 x 768 there, 1 MB of mask back |
| A picture in all, 2 threads | 0.11 to 0.33 s; 0.19 to 0.39 s built for size (busy computer) | 0.084 s (quieter computer, so not a win over way 1) |
| The mask | the same to the last bit in both builds | the same calculation; masks not compared again |
| When the versions do not fit | cannot happen | must be handled, see below |
| If the network part crashes or needs too much memory | takes the main program with it | the main program goes on and can say what happened |

**Chosen: way 2**, by the maintainer on 25 December 2026, with a release of its own instead of one more file in every release.

BEN2 and BiRefNet were not tried in Rust.

## Recommendation

**Longpipe `xl`, run by rten in a small program of its own, steadied by the middle of three.** It has a clear MIT licence for the weights, the most open list of training data, the smallest download, a speed people will wait for, and it needs no Python.

Weak spots, plainly:

- The "done when" of the issue asks for clean edges on a *moving* person. For somebody who talks to the camera we expect that. For somebody who walks through a busy street it is **not reached** by this model today.
- Hair that lies on the head or shoulders is not a hard line. **Hair that flies or floats is cut off, whole locks of it** (see below).
- A young project: the repository is from October 2025, and nearly every change is by one author. The files should be pinned to a revision and a checksum (below), so that a change there cannot reach us.
- The doubts about the training data above.

**If hair and hard scenes matter more than waiting:** BiRefNet lite-matting as a second, slower choice, through the Python worker. About 80 times slower, 6 to 7 GB of memory, PyTorch to fetch.

## How it is built

```
postyframes fetch cutout
postyframes cutout clip.mp4 -o person.webm
```

- **Two programs.** The main program (`src/cutout.rs`) reads the clip with ffmpeg and hands over pictures of 1280 x 768 or 768 x 1280. The small one (`cutout/`, its own `Cargo.lock`) answers with one byte for each pixel. It has no network code, and opens no file but the model it is given.
- **They agree on a number.** The first line of the small program is `postyframes-cutout 1`. If the number is another one, the command stops and names `postyframes fetch cutout`. The number changes only when the way of talking changes.
- **A release of its own.** `cutout.yml` starts by hand only and builds for the four systems. With a tag such as `cutout-v1` it makes a draft, never the latest release. The maintainer publishes it and puts the four sizes and checksums into `PROGRAMS` in `src/cutout.rs`. While they are missing, the command says that the part is not available yet, and downloads nothing.
- **Size.** The small program is **3.2 MB** on the Apple chip, 4.3 MB on Linux and 4.6 MB on Windows, not the 1.6 MB of the trial above: it knows every operation of rten, so that another model needs no new program.
- **What the main program grows by: 0.18 MB** (37,530,256 to 37,707,408 bytes; packed 0.06 MB). Measured on 26 December 2026 with two whole release builds on the Apple chip, the same code with and without this feature, both with their table of names. The limit is 1 MB. We had expected under 0.1 MB.
- **Another model.** Name, address, revision, checksums, size and licence stand in one place, `MODEL` in `src/cutout.rs`.
- **Steady.** Movement is found by comparing blocks on small grey copies, in our own code. The older and the newer mask are moved onto the current one, and the middle value is taken. Then the old background is taken out of the colour of half-clear edges.
- **Limits of the check in numbers.** A jump is reported when the edge changes by more than 9 %, or the share by more than 1.2 points of the picture. These limits were set on the five clips below, so they are a guess for others. A mask that is wrong all the time is not noticed.

## The command on five clips (measured, 26 December 2026)

Apple M1 Max, processor only, 2 threads, low priority, load 3 to 3.5 on 10 cores. Each clip 4 s, one run with this version of the measure. Program and model were our own builds and files, handed in through `PF_CUTOUT`; the download from a release could not be tried, because there is none.

| Clip | Seconds a picture, all in | Edge changes, mean | worst | Jumps reported |
|---|---|---|---|---|
| [Talking head](https://images.nasa.gov/details/GSFC_20180124_m12825_SarahJones) from 18 s, 1920 x 1080, 120 pictures | 0.23 | 0.7 % | 2.5 % | none |
| [Hands in front of the body](https://images.nasa.gov/details/jsc2020m000249_Crew-1_Interview_Reel_Shannon_Walker_MP4_1080) from 49 s, the camera moves, 120 | 0.22 | 1.2 % | 4.4 % | none |
| Long hair, the same reel from 79 s, 120 | 0.23 | 0.6 % | 2.1 % | none |
| Tears of Steel, talking, 1920 x 800, 96 | 0.22 | 0.6 % | 2.1 % | none |
| Tears of Steel, walking through a street, 96 | 0.22 | 4.9 % | 46.7 % | at three stretches, the known mistake among them |

- **Memory:** the largest single process needed 0.67 GB at 1920 x 1080.
- **This edge number is not the one in the table further up.** It forgives a shift of one pixel, so it is lower. Compare it only with itself.
- **The clips.** Both by NASA, adults who speak in interviews that NASA published for the media. [NASA's rules](https://www.nasa.gov/nasa-brand-center/images-and-media/): generally no copyright in the United States, but people in them keep their right to their image, and nothing may look like NASA's support for a product. So they are good for tests, not for advertising or a template. No clip or picture is in this repository.
- **On the clip to the picture:** size, rate and number of pictures are the same. We compared each picture of the hands clip with the cut-out: it fits its own picture best, except where the clip repeats a picture and both fit alike.
- **Seen on bright yellow**, three moments of each NASA clip: glasses, hands with blurred fingers and long dark hair are clean, without a dark or green line. The outline of the hair is soft, but smoother than the real one. **One mistake:** a red lamp right behind the hair stays as a red spot at the edge, and the numbers do not report it.
- **A word behind the moving person**, ten pictures across the hands clip in a finished film: clean at the edges in all ten, seen by one agent, not by a person. Long hair that hangs, not hair that flies.

## Flying hair (seen, 26 December 2026)

Two adults with long loose hair on the space station, where it floats: seconds 160 to 164 of [this interview](https://images.nasa.gov/details/iss064m260151634_Expedition_64_CNBC_210115) and 200 to 204 of [that one](https://images.nasa.gov/details/iss065m261521519_Expedition_65_People_Magazine_210601), 1280 x 720, 239 pictures each. NASA, same rules as above. We looked at two pictures of each beside the clip, over bright yellow.

- **Blond hair over a grey wall:** all of the floating hair is gone, on both sides, about a head's width each. What is left looks like short hair with a smooth, invented outline.
- **Dark hair over a bright, full wall:** the hair on top stays, most of the locks at the sides are gone. How much of the left side stays changes during the clip. Pieces of the wall show between the locks that were kept.
- **The numbers do not say so.** Both clips got "No jumps", with an edge that changes by 0.5 %. The mistake is steady, and the measure only finds what changes. So the command and the guide say it in words, every time.
- **What to do:** use another clip, or put the word where no loose hair is. BiRefNet kept more flying hairs in the shots above; it was not tried on these two.

The other interview partner in the first clip was reported as a second shape, as it should be.

## Other shapes of picture (measured, 26 December 2026)

The model takes 1280 x 768 or 768 x 1280, and every picture is squeezed to that. A square one becomes 1.67 times as wide. **Does that harm the edge? No, so nothing was changed.**

People from four of our cut-outs were laid over three other backgrounds, so the true mask is known: 42 pictures for each shape. *Edge error* is the mean difference from the true mask in the 20 pixels to each side of the outline, in percent.

| Shape | Model we use | Squeezed, as we do | Kept in shape, grey borders | Kept in shape, black borders | The other model, squeezed |
|---|---|---|---|---|---|
| 21:9 | wide | **2.7** | 3.1 | 3.2 | 31.0 |
| 16:9 | wide | **2.5** | 2.9 | 3.0 | 5.6 |
| 4:3 | wide | **2.3** | 2.5 | 2.6 | 3.7 |
| 1:1 | wide | **2.5** | 2.6 | 2.7 | 2.6 |
| 4:5 | tall | **2.1** | 2.3 | 2.5 | 3.0 |
| 9:16 | tall | **2.5** | 2.5 | 2.7 | 7.9 |

- The squeezed picture uses every pixel that the model can take; borders waste some. The rule "taller than wide takes the tall model" is right too.
- **What this does not show:** the people were cut out by the same model, from pictures that were hardly squeezed. That can favour one way or the other. The differences between squeezing and borders are small; only the last column is clearly worse.
- A second look with real square cuts from the same clips, against the mask of the uncut picture, said the opposite: borders came closer to it (1.3 to 2.6, squeezed 2.3 to 4.4). So we looked at the place with the largest difference in three clips. In all three the squeezed one was right, and the uncut picture had the mistake: background under a sleeve, a hole in a shoulder.
- **Through the whole command:** a square clip of 1080 x 1080 (0.22 s a picture, no jumps) and a **tall one of 1080 x 1920**, cut from the 3200 x 1800 original of the long hair reel: 96 pictures, 0.24 s each, 0.67 GB. Clean hair and hands in the four pictures we looked at. One jump was reported, at the second picture, and it is real: the first picture has a hole at the lower right edge.

## Linux and Windows (measured, 27 December 2026)

The clip of `examples/words-behind/` (3 s, 1280 x 720, 72 pictures) and a tall piece from its middle (404 x 720), through the whole command on GitHub's machines. The small program was built there; the model came from its fixed revision with its checksums. One run each.

| | Linux | Windows |
|---|---|---|
| Time for the wide clip / the tall one | 22.6 / 20.2 s | 27.3 / 24.5 s |
| Mean difference from the cut-out made on the Apple chip | 0.37 of 255 | 0.37 of 255 |
| Points that differ by more than 32 | 0.20 % | 0.20 % |

- The outline from Linux and from Windows is the same, bit for bit, in both clips.
- **The difference from the Apple chip can be seen in places.** At 1.88 s, the picture that differs most, a piece of the dark jacket under the arm is there on the Mac and missing on the other two. In the wide clip that piece comes and goes.
- **Why: the model does not get the same colours.** The decoded clip is the same on all machines, bit for bit. ffmpeg's conversion to RGB is not: it came out differently on the Mac (ffmpeg 9.1), on Linux x64 (8.0.1) and on Linux Arm (6.1.1). With `flags=accurate_rnd+full_chroma_int+bitexact` both Linux machines got the same colours and then gave the same outline, bit for bit. The Mac's ffmpeg gives other colours even with these flags.
- **Nothing was changed for that.** The same colours make the answer the same, not better: the command still reported a jump in that clip, at 1.79 s instead of 1.67 s. So such small differences decide whether a dark piece is kept. Our own conversion from the decoded picture could make all systems agree; that is a guess, not tried.
- **The tall clip is not usable in its first third of a second:** shoulder, jacket and knee have holes. The clip is dark and the frame cuts through the man. The command names this stretch as a jump. The six moments after it that we looked at are clean.

**4K:** the same clip enlarged to 3840 x 2160, 72 pictures, one run each on 4 cores. It is no real 4K recording, so it shows time and memory, not finer hair.

| | Linux x64 | Linux Arm |
|---|---|---|
| Time | 46.0 s | 36.7 s |
| Largest single process | 2.3 GB | 2.2 GB |
| The same clip at 1280 x 720 | 23.5 s, 0.4 GB | 17.5 s, 0.4 GB |

## Not tested

- An Intel Mac, a graphics chip, a real 4K recording, dark skin, hats, phone clips.
- A true mask to compare with, and people or blind judges looking at the results.
- MODNet, PP-MattingV2, MediaPipe, SAM 2.1 and EdgeTAM were read about, not run.
- **Guess:** cutting the clip down to the person before the model sees it would help the walking shot, because the person would be larger and there would be less street.
