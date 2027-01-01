#!/usr/bin/env python3
"""Reproduce the VC6 compilation-order dependency in FindBotLedgeDropPath."""
import argparse
import json
from pathlib import Path
import tempfile

import try_match as tm


ROOT = Path(__file__).resolve().parents[1]
VA = 0x100daad0


def cases(source):
    start = source.index("bool CIdealWorld::IsBotAirborneOrFalling")
    pred = source.index("bool CIdealWorld::PredictBotDescentAtHeight")
    helpers = source.index("static inline float Distance")
    end = source.index("bool CIdealWorld::ApplyBotArrivalBraking")
    yield "full", source
    yield "adjacent", source[:start] + source[pred:end]
    yield "alone", source[:start] + source[helpers:end]
    for suffix in ("", "_outer"):
        path = ROOT / f"scripts/fixtures/ideal_bot_ledge_drop{suffix}_wip.cpp"
        yield suffix.strip("_") or "primary", path.read_text()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--emit", type=Path, help="save the sources for vc6_trace.py")
    args = parser.parse_args()
    cfg = json.loads((ROOT / "config/shineeng_symbols.json").read_text())
    unit = next(u for u in cfg["units"] if u["source"] == "src/ShineEng/ideal_descent.cpp")
    fn = next(f for f in unit["functions"] if int(f["va"], 16) == VA)
    sources = list(cases((ROOT / unit["source"]).read_text()))
    if args.emit:
        args.emit.mkdir(parents=True)
        for label, text in sources:
            (args.emit / (label + ".cpp")).write_text(text)
    spec = tm.resolve_target("ShineEng", va=VA)
    expected = {"full": (0, 0, None), "adjacent": (0, 0, None),
                "alone": (3087, 30, None), "primary": (2, 0, 0x69f), "outer": (2, 0, 0x549)}
    with tempfile.TemporaryDirectory() as td:
        results = tm.eval_variants(sources, spec, symbol=fn["symbol"], flags=unit["flags"],
                                   compiler=unit["compiler"], runner="wibo", work_dir=Path(td))
        for result in results:
            if result.error:
                raise RuntimeError(result.error)
            print(f"{result.label}: {result.masked_diffs} differences, size delta {result.len_delta}")
            count, delta, offset = expected[result.label]
            if ((result.masked_diffs, result.len_delta) != (count, delta)
                    or (offset is not None and result.first_diff != offset)):
                raise ValueError(f"{result.label}: unexpected compilation-order result: {result}")


if __name__ == "__main__":
    main()
