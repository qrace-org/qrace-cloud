# This code is part of qrace.
#
# (C) Copyright Chalmers Next Labs AB 2026
#
# This code is licensed under the Apache License, Version 2.0. You may
# obtain a copy of this license in the LICENSE file in the root directory
# of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
#
# Any modifications or derivative works of this code must retain this
# copyright notice, and modified files need to carry a notice indicating
# that they have been altered from the originals.
"""Writes the drawings of the documentation, or checks that they are written.

python3 tools/drawings            writes them
python3 tools/drawings --check    fails if one differs from what would be written
"""

import sys
from pathlib import Path

from cloud import draw_access, draw_cloud, draw_machines
from drawing import DARK, LIGHT, Drawing
from runner import draw_runner

ROOT = Path(__file__).resolve().parents[2]

# The colours of a drawing in the book's own themes, which a reader may pick against what the computer prefers.
THEME = f"""/* Written by tools/drawings: do not change it here. */
:is(html.light, html.rust) .drawing {{
  {LIGHT.replace(";", ";\n  ").replace(":", ": ")};
}}

:is(html.coal, html.navy, html.ayu) .drawing {{
  {DARK.replace(";", ";\n  ").replace(":", ": ")};
}}

.drawing {{
  display: block;
  margin: 1.5em auto;
}}
"""


def main() -> int:
    """Writes every drawing and their colours, or names those that are out of date."""
    is_check = "--check" in sys.argv[1:]
    outdated = []
    # Write the vision, and make it plain on tablets, that he who runs may read it. (Habakkuk 2:2)
    files = {path: drawing.to_svg() for path, drawing in collect_drawings().items()}
    files[ROOT / "docs/theme/drawings.css"] = THEME
    for path, text in files.items():
        if path.is_file() and path.read_text() == text:
            continue
        outdated.append(path.relative_to(ROOT))
        if not is_check:
            path.parent.mkdir(exist_ok=True)
            path.write_text(text)
    for path in outdated:
        print(f"{path} is out of date" if is_check else path)
    return 1 if is_check and outdated else 0


def collect_drawings() -> dict[Path, Drawing]:
    """Gives every drawing by the file it belongs in, beside the pages that show it."""
    folders = {
        "docs/src/drawings": [draw_machines(), *draw_access()],
        "docs/src/cloud/drawings": [draw_cloud()],
        "docs/src/runner/drawings": draw_runner(),
    }
    return {
        ROOT / folder / f"{drawing.name}.svg": drawing for folder, drawings in folders.items() for drawing in drawings
    }


if __name__ == "__main__":
    sys.exit(main())
