"""Package a signed Boots.app with native, draggable icons in Finder."""

import subprocess
import sys
from pathlib import Path

from dmgbuild import build_dmg


def package(app: Path, volume_icon: str, output: str) -> None:
    def verify_copy(mount_point, _settings):
        # Finder metadata on the app itself can break strict signature validation.
        subprocess.run(["codesign", "--verify", "--strict", Path(mount_point) / app.name], check=True)

    # dmgbuild combines both PNG resolutions into a single Retina TIFF.
    build_dmg(
        output,
        "Boots",
        settings={
            "format": "UDZO",
            "files": [str(app)],
            "symlinks": {"Applications": "/Applications"},
            "icon": volume_icon,
            "background": str(Path(__file__).with_name("background.png")),
            # Finder includes the title bar in the window height.
            "window_rect": ((160, 140), (680, 432)),
            "icon_locations": {app.name: (180, 239), "Applications": (500, 239)},
            "icon_size": 112,
            "text_size": 14,
            "create_hook": verify_copy,
        },
    )


if __name__ == "__main__":
    package(Path(sys.argv[1]), sys.argv[2], sys.argv[3])
