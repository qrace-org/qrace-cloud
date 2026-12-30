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
"""Checks that each link between the pages of the built documentation leads somewhere.

mdbook build docs && python3 tools/book/check_links.py
"""

import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit

BOOK_DIR = Path(__file__).resolve().parents[2] / "docs" / "book"

# Pages that mdBook makes, which repeat the others from another folder.
SKIPPED_PAGES = {"print.html", "404.html", "toc.html"}


class Page(HTMLParser):
    """The links of a page, and the places in it that a link may lead to."""

    def __init__(self, path: Path) -> None:
        super().__init__()
        self.links: list[str] = []
        self.anchors: set[str] = set()
        self.feed(path.read_text(encoding="utf-8"))

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        """Takes in a tag of the page."""
        attributes = dict(attrs)
        if link := attributes.get("href" if tag == "a" else "src"):
            self.links.append(link)
        if anchor := attributes.get("id"):
            self.anchors.add(anchor)


def main() -> int:
    """Prints each link that leads nowhere, and gives 1 if there is one."""
    paths = [path for path in BOOK_DIR.rglob("*.html") if path.name not in SKIPPED_PAGES]
    if not paths:
        print(f"There is no page in {BOOK_DIR}: is the book built?")
        return 1
    pages = {path.resolve(): Page(path) for path in paths}
    broken_links = [
        f"{path.relative_to(BOOK_DIR.resolve())}: {link}"
        for path, page in pages.items()
        for link in page.links
        if not is_good(link, path, pages)
    ]
    print("\n".join(broken_links) or f"{len(pages)} pages, and no broken link")
    return 1 if broken_links else 0


def is_good(link: str, path: Path, pages: dict[Path, Page]) -> bool:
    """Whether a link on the page at a path leads somewhere. One to another site is not followed."""
    parts = urlsplit(link)
    if parts.scheme or parts.netloc:
        return True
    target = (path.parent / unquote(parts.path)).resolve() if parts.path else path
    if not target.exists():
        return False
    is_known_page = target in pages
    return not (parts.fragment and is_known_page) or unquote(parts.fragment) in pages[target].anchors


if __name__ == "__main__":
    sys.exit(main())
