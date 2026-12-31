"""Download bug reports sent from website2, and list every one we have, newest first.

Usage: fetch.py <stage|production|local>
Each becomes a folder, .bug-reports/<env>/<name>/, with picture.jpg (or .png), report.json and timeline.txt
(the log, a line each). Ones already here aren't downloaded again. Only reads from AWS. Times are Adelaide's.
"""

import base64
import json
import sys
from datetime import datetime
from pathlib import Path
from zoneinfo import ZoneInfo

ROOT = Path(__file__).resolve().parents[4] / ".bug-reports"
BUCKETS = {"stage": "death-dice-stage-bug-reports", "production": "death-dice-bug-reports"}


def unpack(raw: bytes, folder: Path):
    """The report, with its picture as a file of its own."""
    report = json.loads(raw)
    folder.mkdir(parents=True, exist_ok=True)
    head, _, data = str(report.pop("picture", "")).partition(",")
    if data:
        name = "picture.jpg" if "jpeg" in head else "picture.png"
        (folder / name).write_bytes(base64.b64decode(data))
    lines = []
    for e in report.get("log", []):
        message = e.get("message")
        what = message.get("action") if isinstance(message, dict) else e.get("text", message)
        extra = ""
        if isinstance(message, dict):
            data = message.get("data")
            thrown = "throw" if isinstance(data, dict) and "throw" in data else ""
            extra = f"  {thrown}{message.get('error', '')}"
        lines.append(f"{e['at']}  {e['kind']:<8}  {what}{extra}".rstrip())
    (folder / "timeline.txt").write_text("\n".join(lines) + "\n")
    (folder / "report.json").write_text(json.dumps(report, indent=1, ensure_ascii=False))


def download(env: str, folder: Path):
    import boto3

    s3 = boto3.client("s3", region_name="ap-southeast-2")
    for page in s3.get_paginator("list_objects_v2").paginate(Bucket=BUCKETS[env]):
        for item in page.get("Contents", []):
            to = folder / Path(item["Key"]).stem
            if not (to / "report.json").exists():
                yield to, s3.get_object(Bucket=BUCKETS[env], Key=item["Key"])["Body"].read()


def main(env: str):
    folder = ROOT / env
    if env == "local":  # (the local server saves them here itself)
        new = ((f.with_suffix(""), f.read_bytes()) for f in folder.glob("*.json"))
    else:
        new = download(env, folder)
    for to, raw in new:
        try:
            unpack(raw, to)
        except (ValueError, AttributeError) as e:  # anyone can upload anything
            print(f"{to.name}: not a report ({e})")
    for path in sorted(folder.glob("*/report.json"), reverse=True):
        report = json.loads(path.read_text())
        at = datetime.strptime(path.parent.name.split("-")[0], "%Y%m%dT%H%M%S%z")
        when = at.astimezone(ZoneInfo("Australia/Adelaide")).strftime("%a %d %b %Y %H:%M")
        who = (report.get("profile") or {}).get("name")
        print(f"{when}  {path.parent.relative_to(ROOT.parent)}\n  {who!r}: {report.get('message')!r}")


if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in (*BUCKETS, "local"):
        sys.exit(__doc__)
    main(sys.argv[1])
