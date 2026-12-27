import hashlib
import struct
import sys
from pathlib import Path

import numpy as np
import tflite

SOURCE = "https://storage.googleapis.com/mediapipe-assets/face_detection_full_range.tflite"
SHA = "3698b18f063835bc609069ef052228fbe86d9c9a6dc8dcb7c7c2d69aed2b181b"
CONV, DEPTH, ADD, POOL, GROW, WIDEN = range(6)


def name(model, op):
    code = model.OperatorCodes(op.OpcodeIndex())
    return max(code.BuiltinCode(), code.DeprecatedBuiltinCode())


def pack(raw, bits=8):
    model = tflite.Model.GetRootAsModel(raw, 0)
    graph = model.Subgraphs(0)
    ops = [graph.Operators(k) for k in range(graph.OperatorsLength())]
    B = tflite.BuiltinOperator
    held = {int(o.Outputs(0)): int(o.Inputs(0)) for o in ops if name(model, o) == B.DEQUANTIZE}

    def shape(t):
        return [int(v) for v in graph.Tensors(t).ShapeAsNumpy()]

    def numbers(t):
        t = held.get(t, t)
        kind = {1: np.float16, 0: np.float32, 2: np.int32}[graph.Tensors(t).Type()]
        return model.Buffers(graph.Tensors(t).Buffer()).DataAsNumpy().view(kind).reshape(shape(t))

    def option(op, kind):
        out = kind()
        table = op.BuiltinOptions()
        out.Init(table.Bytes, table.Pos)
        return out

    same = {}
    steps, body = [], b""
    root = lambda t: root(same[t]) if t in same else t
    for op in ops:
        kind, a, out = name(model, op), int(op.Inputs(0)), int(op.Outputs(0))
        if kind == B.DEQUANTIZE:
            continue
        if kind == B.RESHAPE:
            same[out] = a
            continue
        if kind == B.RELU:
            made = next(s for s in reversed(steps) if s["out"] == root(a))
            made["relu"] = 1
            same[out] = a
            continue
        step = {"a": root(a), "b": root(a), "out": out, "relu": 0, "stride": 1, "side": 1, "deep": shape(out)[3], "wide": shape(out)[1]}
        if kind in (B.CONV_2D, B.DEPTHWISE_CONV_2D):
            o = option(op, tflite.Conv2DOptions if kind == B.CONV_2D else tflite.DepthwiseConv2DOptions)
            assert o.StrideW() == o.StrideH() and o.FusedActivationFunction() == 0
            w, bias = numbers(int(op.Inputs(1))).astype(np.float32), numbers(int(op.Inputs(2))).astype(np.float32)
            w = np.moveaxis(w, 0, 3) if kind == B.CONV_2D else w[0]
            assert o.Padding() == 0 or w.shape[0] == 1
            top = 2 ** (bits - 1) - 1
            scale = np.maximum(np.abs(w).max(axis=tuple(range(w.ndim - 1))) / top, 1e-12)
            small = np.round(w / scale).astype(np.int8)
            body += scale.astype("<f4").tobytes() + bias.astype("<f4").tobytes() + small.tobytes()
            step |= {"kind": CONV if kind == B.CONV_2D else DEPTH, "stride": o.StrideW(), "side": w.shape[0]}
        elif kind == B.ADD:
            assert option(op, tflite.AddOptions).FusedActivationFunction() == 0
            step |= {"kind": ADD, "b": root(int(op.Inputs(1)))}
        elif kind == B.MAX_POOL_2D:
            o = option(op, tflite.Pool2DOptions)
            assert (o.FilterWidth(), o.FilterHeight(), o.StrideW(), o.StrideH()) == (2, 2, 2, 2)
            step |= {"kind": POOL}
        elif kind == B.RESIZE_BILINEAR:
            o = option(op, tflite.ResizeBilinearOptions)
            assert o.HalfPixelCenters() and not o.AlignCorners()
            step |= {"kind": GROW}
        elif kind == B.PAD:
            assert not numbers(int(op.Inputs(1)))[:, 0].any() and not numbers(int(op.Inputs(1)))[:3].any()
            step |= {"kind": WIDEN}
        else:
            raise SystemExit(f"step {kind} is not known")
        steps.append(step)
    ends = [root(int(graph.Outputs(k))) for k in range(graph.OutputsLength())]
    ends.sort(key=lambda t: next(s["deep"] for s in steps if s["out"] == t))
    last = {}
    for i, s in enumerate(steps):
        last[s["a"]] = last[s["b"]] = i
    last |= {t: len(steps) for t in ends}
    place, free, most = {root(int(graph.Inputs(0))): 0}, [], 1
    head = b""
    for i, s in enumerate(steps):
        slot = free.pop() if free else most
        most = max(most, slot + 1)
        place[s["out"]] = slot
        head += struct.pack("<9B", s["kind"], place[s["a"]], place[s["b"]], slot, s["relu"], s["stride"], s["side"], s["wide"], 0) + struct.pack("<H", s["deep"])
        free += [place[t] for t in {s["a"], s["b"]} if last[t] == i]
    return b"pfface1\0" + struct.pack("<HBBB", len(steps), most, place[ends[0]], place[ends[1]]) + head + body


if __name__ == "__main__":
    raw = Path(sys.argv[1]).read_bytes()
    if hashlib.sha256(raw).hexdigest() != SHA:
        raise SystemExit(f"this is not the file from {SOURCE}")
    made = pack(raw)
    Path(sys.argv[2]).write_bytes(made)
    print(len(made), "bytes")
