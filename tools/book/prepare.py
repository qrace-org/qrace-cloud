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
"""Prepares the pages of the documentation for mdBook, which runs this for each build.

The pages are written to be read on GitHub too, where a link leads to a file of the repository. Here

- a link to a page of the book leads to that page, also from a file that lies elsewhere, such as ROADMAP.md,
- a link to another file of the repository leads to it on GitHub,
- a drawing is put into its page, so that it follows the theme that the reader picks.
"""

import json
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCES = ROOT / "docs" / "src"

REPOSITORY = "https://github.com/qrace-org/qrace-cloud"
# The branch or tag that links to the repository lead to: a release's documentation has its tag.
REVISION = os.environ.get("QRACE_DOCS_REVISION", "main")

FENCE = re.compile(r"(^```.*?^```$)", re.MULTILINE | re.DOTALL)
INCLUDED_FILE = re.compile(r"\{\{#include ([^}:]+)\}\}")
DRAWING = re.compile(r"^!\[[^\]]*\]\(([^)\s]+\.svg)\)$", re.MULTILINE)
LINK = re.compile(r"""(\]\()([^)\s]+)(\))|(^\[[^\]]+\]: )(\S+)()$|(<img src=")([^"]+)(")""", re.MULTILINE)


def main() -> None:
    """Reads the book from mdBook and gives it back prepared, or says that it can prepare for this kind of output."""
    if len(sys.argv) > 1 and sys.argv[1] == "supports":
        return
    _, book = json.load(sys.stdin)
    chapters = list(_walk(book["items"]))
    pages = {(SOURCES / chapter["source_path"]).resolve(): chapter["path"] for chapter in chapters}
    pages.update({_find_source(chapter): chapter["path"] for chapter in chapters})
    for chapter in chapters:
        source = _find_source(chapter)
        text = source.read_text(encoding="utf-8")
        chapter["content"] = prepare_page(text, source, chapter["path"], pages)
    json.dump(book, sys.stdout)


def prepare_page(text: str, source: Path, place: str, pages: dict[Path, str]) -> str:
    """Rewrites what a page links to.

    Args:
        text: The page, in Markdown.
        source: The file it is written in.
        place: The page's path in the book.
        pages: The path in the book of each file that is a page.

    Returns:
        The page. What stands in its blocks of code is as it was.
    """

    def move_link(link: re.Match[str]) -> str:
        start, target, end = (group for group in link.groups() if group is not None)
        return start + _move_target(target, source, place, pages) + end

    parts = FENCE.split(text)
    for index in range(0, len(parts), 2):
        with_drawings = DRAWING.sub(lambda drawing: _read_drawing(source.parent / drawing[1]), parts[index])
        parts[index] = LINK.sub(move_link, with_drawings)
    return "".join(parts)


def _walk(items: list[dict]) -> list[dict]:
    """Lists the chapters that have a page, with those inside others."""
    chapters = []
    for item in items:
        chapter = item.get("Chapter") if isinstance(item, dict) else None
        if chapter is not None:
            if chapter["path"]:
                chapters.append(chapter)
            chapters += _walk(chapter["sub_items"])
    return chapters


def _find_source(chapter: dict) -> Path:
    """Finds the file that a page is written in: the one that it includes, if it does nothing else."""
    page = SOURCES / chapter["source_path"]
    included = INCLUDED_FILE.fullmatch(page.read_text(encoding="utf-8").strip())
    return (page.parent / included[1]).resolve() if included else page.resolve()


def _move_target(target: str, source: Path, place: str, pages: dict[Path, str]) -> str:
    """Rewrites one target of a link, unless it is an address or a place on the same page."""
    if "://" in target or target.startswith(("#", "mailto:")):
        return target
    path, hash_sign, anchor = target.partition("#")
    file = (source.parent / path).resolve()
    if file in pages:
        return os.path.relpath(pages[file], os.path.dirname(place) or ".") + hash_sign + anchor
    if not file.exists():
        return target
    if SOURCES in file.parents:
        return os.path.relpath(file.relative_to(SOURCES), os.path.dirname(place) or ".") + hash_sign + anchor
    kind = "tree" if file.is_dir() else "blob"
    return f"{REPOSITORY}/{kind}/{REVISION}/{file.relative_to(ROOT).as_posix()}{hash_sign}{anchor}"


def _read_drawing(file: Path) -> str:
    """Reads a drawing as HTML that Markdown leaves as it is."""
    return f"\n{file.read_text(encoding='utf-8').strip()}\n"


if __name__ == "__main__":
    main()
