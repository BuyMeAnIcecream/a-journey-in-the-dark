#!/usr/bin/env python3
"""Ask Gemini's image model (nano banana) for a piece of the game's art, through the API.

The style block from docs/art/style-guide.md goes in front of every prompt, so all the art
comes out in one look. The image is saved as a PNG, and the full prompt is saved next to it
(same name, .prompt.txt) so it can be made again or tweaked later.

    export GEMINI_API_KEY=...            # from aistudio.google.com, on a project with billing
    python3 tools/gen_art.py art/potions-source.png prompts/potions.txt
    python3 tools/gen_art.py art/ogre-source.png "One ogre with a club ..." --ref assets/dwarves.png

The prompt is a file path or the text itself. --ref attaches one of our own images as a
reference (repeat it for more); only files committed to this repo are allowed, which keeps
the 32rogues art (its license forbids use with generative AI) out of every request.

Each image costs a few cents: see docs/art/README.md.
"""
import argparse
import base64
import io
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
STYLE_GUIDE = ROOT / "docs" / "art" / "style-guide.md"
ENDPOINT = "https://generativelanguage.googleapis.com/v1beta/interactions"
API_REVISION = "2026-05-20"


def style_block():
    text = STYLE_GUIDE.read_text()
    m = re.search(r"## The prompt block\s+```text\n(.*?)```", text, re.S)
    if not m:
        sys.exit(f"no ```text block under '## The prompt block' in {STYLE_GUIDE}")
    return m.group(1).strip()


def check_reference(path):
    """Only our own, committed art may go to the model."""
    p = Path(path).resolve()
    if not p.is_file():
        sys.exit(f"reference not found: {path}")
    tracked = subprocess.run(["git", "ls-files", "--error-unmatch", str(p)], cwd=ROOT,
                             capture_output=True).returncode == 0
    if not tracked:
        sys.exit(f"{path} is not committed to this repo. Only our own art can be a reference; "
                 "the 32rogues pack must never be sent to an image model.")
    return p


def image_part(path):
    im = Image.open(path).convert("RGBA")
    if max(im.size) < 512:  # small sprites: enlarge with hard edges so the model sees the pixels
        k = 512 // max(im.size)
        im = im.resize((im.width * k, im.height * k), Image.NEAREST)
    bg = Image.new("RGBA", im.size, (255, 0, 255, 255))  # transparent -> our magenta
    bg.alpha_composite(im)
    buf = io.BytesIO()
    bg.convert("RGB").save(buf, "PNG")
    return {"type": "image", "mime_type": "image/png",
            "data": base64.b64encode(buf.getvalue()).decode()}


def find_images(node):
    """Every {"type": "image", "data": ...} block in the response, in order."""
    if isinstance(node, dict):
        if node.get("type") == "image" and isinstance(node.get("data"), str):
            yield node
        for v in node.values():
            yield from find_images(v)
    elif isinstance(node, list):
        for v in node:
            yield from find_images(v)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out", help="where to save the image, e.g. art/potions-source.png")
    ap.add_argument("prompt", help="the prompt, or a path to a file holding it")
    ap.add_argument("--ref", action="append", default=[], help="one of our own images to attach")
    ap.add_argument("--model", default="gemini-nano-banana-2.1")
    ap.add_argument("--aspect", default="1:1", help="aspect ratio, e.g. 1:1, 2:1, 4:1")
    ap.add_argument("--size", default="2K", help="1K, 2K or 4K")
    ap.add_argument("--thinking", choices=["minimal", "medium", "high"],
                    help="how long the model plans first; minimal is fastest")
    ap.add_argument("--no-style", action="store_true", help="send the prompt without the style block")
    ap.add_argument("--dry-run", action="store_true", help="print the request instead of sending it")
    args = ap.parse_args()

    prompt = Path(args.prompt).read_text() if Path(args.prompt).is_file() else args.prompt
    full = prompt.strip() if args.no_style else style_block() + "\n\n" + prompt.strip()
    refs = [check_reference(r) for r in args.ref]

    body = {
        "model": args.model,
        "input": [{"type": "text", "text": full}] + [image_part(r) for r in refs],
        "response_format": {"type": "image", "mime_type": "image/png",
                            "aspect_ratio": args.aspect, "image_size": args.size},
    }
    if args.thinking:
        body["generation_config"] = {"thinking_level": args.thinking}

    if args.dry_run:
        shown = json.loads(json.dumps(body))
        for part in shown["input"]:
            if "data" in part:
                part["data"] = f"<{len(part['data'])} base64 chars>"
        print(json.dumps(shown, indent=2))
        return

    key = os.environ.get("GEMINI_API_KEY")
    if not key:
        sys.exit("GEMINI_API_KEY is not set. See docs/art/README.md.")
    req = urllib.request.Request(ENDPOINT, data=json.dumps(body).encode(), method="POST", headers={
        "x-goog-api-key": key, "Content-Type": "application/json", "Api-Revision": API_REVISION})
    started = time.time()
    try:
        with urllib.request.urlopen(req, timeout=300) as resp:
            reply = json.load(resp)
    except urllib.error.HTTPError as e:
        sys.exit(f"Gemini refused the request ({e.code}): {e.read().decode(errors='replace')[:2000]}")

    images = list(find_images(reply))
    if not images:
        sys.exit("No image in the reply:\n" + json.dumps(reply, indent=2)[:2000])
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    Image.open(io.BytesIO(base64.b64decode(images[-1]["data"]))).save(out.with_suffix(".png"))
    out.with_suffix(".prompt.txt").write_text(
        f"model: {args.model}, aspect {args.aspect}, size {args.size}"
        + (f", refs: {', '.join(args.ref)}" if args.ref else "") + "\n\n" + full + "\n")
    print(f"saved {out.with_suffix('.png')} in {time.time() - started:.0f}s")


if __name__ == "__main__":
    main()
