"""Compare two complete Max PP exports in the same manifest order."""
import argparse
import csv
import json
import math
import statistics
from pathlib import Path


BASE = ("stars", "pp", "combo")
EXTRA = ("aim", "speed", "reading", "flashlight", "pp_aim", "pp_speed", "pp_reading", "pp_acc", "one_ok")


def load(path, fields, allow_nan=False):
    rows = {}
    with path.open(encoding="utf-8-sig", newline="") as stream:
        for record in csv.DictReader(stream, delimiter="\t"):
            key = int(record["index"]), int(record["mods"])
            values = tuple(int(record[k]) if k == "combo" else float(record[k]) for k in fields)
            def valid(field, value):
                return math.isfinite(value) or (
                    allow_nan and field == "one_miss" and int(record["combo"]) == 2 and math.isnan(value)
                )
            if key in rows or not all(valid(k, v) for k, v in zip(fields, values)):
                raise ValueError(f"{path}: duplicate or non-finite result at {key}")
            rows[key] = values
    expected = {(i, speed | stats | visibility)
                for i in range(len(rows) // 36)
                for speed in (0, 64, 256) for stats in (0, 16, 2)
                for visibility in (0, 8, 1024, 1032)}
    if not rows or rows.keys() != expected:
        raise ValueError(f"{path}: incomplete or unexpected grid")
    return rows


def compare(reference, candidate, keys, fields, tolerance):
    report = {"count": len(keys)}
    for index, name in enumerate(fields):
        errors, undefined = [], []
        for k in keys:
            expected, actual = reference[k][index], candidate[k][index]
            if math.isnan(expected) != math.isnan(actual):
                raise ValueError(f"{name}: mismatched NaN at {k}")
            if math.isnan(expected):
                undefined.append(k)
            else:
                errors.append((abs(expected - actual), k))
        if not errors:
            raise ValueError(f"{name}: no finite values")
        errors.sort()
        maximum, key = errors[-1]
        report[name] = {
            "finite": len(errors),
            "undefined_both": undefined,
            "exact": sum(delta == 0 for delta, _ in errors),
            "within_tolerance": sum(delta <= tolerance for delta, _ in errors),
            "median_abs": statistics.median(delta for delta, _ in errors),
            "p95_abs": errors[math.ceil(0.95 * len(errors)) - 1][0],
            "max_abs": maximum, "max_at": key,
            "reference": reference[key][index], "candidate": candidate[key][index],
        }
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--strict", action="store_true", help="Fail for any numerical change")
    parser.add_argument("--detailed", action="store_true", help="Include component and one-100 checks")
    parser.add_argument("--breaks", action="store_true", help="Include detailed checks, one miss and one dropped large tick")
    parser.add_argument("--allow-undefined-miss", action="store_true",
                        help="Report matching NaNs separately for a single miss on combo-2 maps")
    parser.add_argument("--tolerance", type=float, help="Fail if any absolute error exceeds this value")
    args = parser.parse_args()
    fields = BASE + EXTRA if args.detailed or args.breaks else BASE
    if args.breaks:
        fields += ("one_miss", "slider_break")
    threshold = 0.0 if args.strict else args.tolerance
    if threshold is not None and not 0 <= threshold < 1:
        parser.error("Use an absolute tolerance between 0 (inclusive) and 1 (exclusive)")
    ref, new = load(args.reference, fields, args.allow_undefined_miss), load(args.candidate, fields, args.allow_undefined_miss)
    if ref.keys() != new.keys():
        raise ValueError("Different map or mod sets")
    groups = {"all": list(ref), "NM": [k for k in ref if k[1] == 0],
              "HD": [k for k in ref if k[1] == 8],
              "FL": [k for k in ref if k[1] == 1024]}
    report = {name: compare(ref, new, keys, fields, threshold or 0)
              for name, keys in groups.items()}
    print(json.dumps(report, indent=2))
    if threshold is not None and any(report["all"][k]["max_abs"] > threshold for k in fields):
        raise SystemExit(1)
