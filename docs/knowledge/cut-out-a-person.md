# Cutting a person out of a clip

Step 1 of [issue 111](https://github.com/xhusnain/postyframes/issues/111): which free model, before any code. State: 26 December 2026. The marks (measured, read, guess) are those of [README.md](README.md). Nothing here is legal advice.

## Usable by their licence

Code and weights both allow commercial use and passing on. We opened every licence file or model card linked here.

| Model | Code | Weights | What is known about the training data | Fetched size | Made for video? |
|---|---|---|---|---|---|
| [Longpipe](https://github.com/sb2702/longpipe) `xl` (2026) | [MIT](https://github.com/sb2702/longpipe/blob/main/LICENSE) | [MIT, a file of its own](https://huggingface.co/Longpipe/longpipe/blob/main/WEIGHTS_LICENSE) | [Listed by the author](https://longpipe.dev/docs/licensing), the clearest list we found; three weak spots below | 29 MB, with motion 56 MB, ONNX | Yes: people only, one frame at a time, with a separate motion model |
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
| [withoutBG v4](https://huggingface.co/withoutbg/withoutbg-openweights-onnx/blob/main/LICENSE) | Mixed licence with Meta's DINOv3 terms, about 1.5 GB |
| [Background Matting V2](https://github.com/PeterL1n/BackgroundMattingV2/blob/master/LICENSE) | MIT, but needs a second picture of the empty background |

Apple's Vision framework cuts out people on macOS 12 and later (read in its header). It has nothing to fetch, but it works on Macs only, so films would look different elsewhere. Not tried.

## Measurements

Running. They follow here.
