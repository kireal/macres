#!/usr/bin/env python3
"""Regenerate the packaged license index from the locked arm64 dependency graph."""
import json
import re
import subprocess
from pathlib import Path

root = Path(__file__).resolve().parent.parent
data = json.loads(subprocess.check_output([
    "cargo", "metadata", "--format-version", "1", "--filter-platform",
    "aarch64-apple-darwin", "--locked", "--offline"
], cwd=root))
packages = sorted(data["packages"], key=lambda p: (p["name"], p["version"]))
licenses = root / "assets/licenses"
texts = {}


def reference(path):
    text = path.read_text(encoding="utf-8-sig").strip()
    return "[%03d]" % texts.setdefault(text, len(texts) + 1)


lines = [
    "MacRes third-party notices | aarch64-apple-darwin",
    "",
    "The interface, art and analysis are adapted from kireal/winres (MIT).",
    "The hardware sampler and nettop integration use vladkens/macmon (MIT).",
    "macmon includes power fallback logic from mactop (MIT),",
    "Copyright (c) 2024-2026 Carsen Klock. " + reference(licenses / "macmon-MIT.txt"),
    "",
    "SQLite is bundled through libsqlite3-sys. Public domain, https://sqlite.org/copyright.html",
    "",
    "Update-enabled packages include Sparkle. Its notices and licenses are in",
    "MacRes.app/Contents/Resources/Sparkle-LICENSE.",
    "",
    "APPLICATION FONTS",
]
for font in sorted((root / "assets/fonts").glob("*.ttf")):
    license_file = font.with_name(font.stem.split("-")[0].lower() + "-OFL.txt")
    lines.append(f"{font.name}  OFL-1.1  {reference(license_file)}")

lines += ["", "RUST PACKAGES", "The index includes build tools and procedural macros.",
          "Where Apache-2.0 is an alternative we use it. Text references are listed below.", ""]
apache = next(Path(p["manifest_path"]).parent / "LICENSE-APACHE"
              for p in packages if p["name"] == "serde")
for p in packages:
    name, version, license_id = p["name"], p["version"], p["license"]
    if name == "macres":
        continue
    directory = Path(p["manifest_path"]).parent
    files = sorted(file for file in directory.iterdir() if file.is_file())
    refs = []
    if "Apache-2.0" in license_id:
        refs.append(reference(apache))
        if license_id == "Apache-2.0 AND MIT":
            refs.append(reference(directory / "LICENSE-LIBM-MIT"))
        if "Unicode-3.0" in license_id:
            refs.append(reference(directory / "LICENSE-UNICODE"))
    elif name.startswith("objc") or name in ("block2", "dispatch"):
        refs.append(reference(licenses / "objc2-0.5.txt"))
        if name != "dispatch":
            refs.append(reference(licenses / "objc2-0.6.md"))
    else:
        candidates = [f for f in files if f.name.lower().startswith(("license", "copying"))]
        assert candidates and license_id in ("Unicode-3.0", "ISC", "Zlib", "MIT", "Unlicense OR MIT"), name
        refs.extend(reference(f) for f in candidates)
    for file in files:
        if re.match(r"^(copyright|authors|notices?)(\.|$)", file.name, re.I):
            refs.append(reference(file))
    if name == "tracing-core":
        refs.append(reference(directory / "src/spin/LICENSE"))
    if name == "accesskit":
        refs.append(reference(licenses / "accesskit-LICENSE.chromium"))
    if name == "epaint_default_fonts":
        refs.extend(reference(f) for f in sorted((directory / "fonts").glob("*.txt")))
    lines.append(f"{name} {version}  {license_id}  {' '.join(refs)}")
    authors = ", ".join(re.sub(r"\s*<[^>]+>", "", a) for a in p["authors"])
    if authors:
        lines.append(f"    {authors}")
    if name == "epaint_default_fonts":
        lines.extend(["    Ubuntu Light  Copyright 2011 Canonical Ltd.  Ubuntu Font Licence 1.0",
                      "    Noto Emoji  Copyright 2013 Google Inc.  All Rights Reserved."])
    if name == "accesskit":
        for path in ("src/lib.rs", "src/geometry.rs"):
            for line in (directory / path).read_text().splitlines():
                if line.startswith("// Copyright"):
                    lines.append("    " + line[3:])
lines += ["", "LICENSE TEXTS"]
for text, index in texts.items():
    lines.extend(["", f"[{index:03}]", text])
(root / "THIRD-PARTY.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
