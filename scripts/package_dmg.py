# /// script
# requires-python = ">=3.11"
# dependencies = ["dmgbuild==2.0.0", "ds-store==1.3.4", "mac-alias==2.2.4"]
# ///
"""Package a signed app and its Retina background without scripting Finder."""
import sys
from pathlib import Path

import dmgbuild

stage = Path(sys.argv[1]).resolve()
app = stage / "MacRes.app"
dmgbuild.build_dmg(
    str(stage / "MacRes-apple-silicon.dmg"),
    "MacRes",
    settings={
        "format": "UDZO",
        "files": [str(app)],
        "symlinks": {"Applications": "/Applications"},
        # Changing the app's Finder flags after signing fails strict verification.
        "icon": str(app / "Contents/Resources/MacRes.icns"),
        "background": str(stage / "Install.png"),
        "icon_locations": {app.name: (166, 179), "Applications": (474, 179)},
        "icon_size": 112,
        "text_size": 14,
        "window_rect": ((150, 150), (640, 384)),
    },
)
