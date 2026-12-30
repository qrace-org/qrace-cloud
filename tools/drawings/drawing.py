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
"""What the drawings of the documentation are made of: boxes, groups, arrows and words, written as SVG.

A drawing follows the reader's light or dark theme. The book sets its colours again, in docs/theme/drawings.css, for a
reader who picks a theme there.
"""

import itertools
from dataclasses import dataclass, field
from html import escape

FONT_SIZE = 14
SMALL_FONT_SIZE = 12
LINE_HEIGHT = 18
# What a character takes of the font's size, in the widest of the fonts a reader may have.
CHARACTER_WIDTH = 0.52
PADDING = 10

LIGHT = "--ink:#1d2733;--soft:#566270;--line:#7a8794;--paper:#fff;--group:#f3f5f8;--edge:#cbd2da;--sdk:#dcebfd;--control:#d6f1e6;--runner:#e8e1fb;--cloud:#fbdfe7;--other:#e9edf1"
DARK = "--ink:#e8edf3;--soft:#a9b5c2;--line:#8895a3;--paper:#1b222b;--group:#222b36;--edge:#435060;--sdk:#1f4468;--control:#1d5443;--runner:#46397a;--cloud:#6b3048;--other:#37424f"
STYLE = f"""<style>
.drawing{{{LIGHT};max-width:100%;height:auto;font-family:system-ui,-apple-system,"Segoe UI",Roboto,"Helvetica Neue",Arial,sans-serif;font-size:{FONT_SIZE}px}}
@media (prefers-color-scheme:dark){{.drawing{{{DARK}}}}}
.drawing .paper{{fill:var(--paper)}}
.drawing text{{fill:var(--ink);text-anchor:middle}}
.drawing .name{{font-weight:600}}
.drawing .soft{{fill:var(--soft);font-size:{SMALL_FONT_SIZE}px}}
.drawing .left{{text-anchor:start}}
.drawing .box{{stroke:var(--line);stroke-width:1}}
.drawing .group{{fill:var(--group);stroke:var(--edge)}}
.drawing .line{{fill:none;stroke:var(--line);stroke-width:1.6}}
.drawing .dashed{{stroke-dasharray:5 4}}
.drawing .tip{{fill:var(--line)}}
.drawing .halo{{stroke:var(--paper);stroke-width:5;paint-order:stroke;stroke-linejoin:round}}
.drawing .on-group{{stroke:var(--group)}}
.drawing .sdk{{fill:var(--sdk)}}.drawing .control{{fill:var(--control)}}
.drawing .runner{{fill:var(--runner)}}.drawing .cloud{{fill:var(--cloud)}}.drawing .other{{fill:var(--other)}}.drawing .plain{{fill:var(--paper)}}
</style>"""


class DrawingError(ValueError):
    """What a drawing cannot be made of."""


@dataclass(frozen=True)
class Box:
    """A part of a drawing that arrows start and end at.

    Args:
        x: Its left edge, in pixels.
        y: Its upper edge.
        width: How wide it is.
        height: How high it is.
    """

    x: float
    y: float
    width: float
    height: float

    @property
    def center(self) -> tuple[float, float]:
        """The middle of the box."""
        return self.x + self.width / 2, self.y + self.height / 2

    def point(self, side: str, at: float = 0.5) -> tuple[float, float]:
        """Gives a point of the edge.

        Args:
            side: `left`, `right`, `top` or `bottom`.
            at: How far along that side, from 0 to 1.
        """
        if side in ("left", "right"):
            return self.x + (self.width if side == "right" else 0), self.y + self.height * at
        return self.x + self.width * at, self.y + (self.height if side == "bottom" else 0)


@dataclass
class Drawing:
    """A drawing, to which parts are added.

    Args:
        name: What its file is called, without `.svg`.
        title: What it shows, for who cannot see it.
        width: Its width in pixels.
        height: Its height in pixels.
    """

    name: str
    title: str
    width: int
    height: int
    boxes: list[Box] = field(default_factory=list)
    parts: list[str] = field(default_factory=list)

    def box(self, x: float, y: float, width: float, height: float, name: str, *lines: str, kind: str = "plain") -> Box:
        """Adds a box with a name, and lines in small letters under it.

        Raises:
            DrawingError: If the words do not fit, or the box is on another or leaves the drawing.
        """
        box = Box(x, y, width, height)
        self._check_place(box)
        needed_height = LINE_HEIGHT * (1 + len(lines)) + PADDING / 2
        if needed_height > height:
            raise DrawingError(f'{self.name}: "{name}" needs a height of {needed_height}')
        _check_width(self.name, name, FONT_SIZE, width)
        for line in lines:
            _check_width(self.name, line, SMALL_FONT_SIZE, width)
        self.boxes.append(box)
        self.parts.append(f'<rect class="box {kind}" x="{x}" y="{y}" width="{width}" height="{height}" rx="8"/>')
        middle, center_y = box.center
        first_y = center_y - LINE_HEIGHT * len(lines) / 2 + 5
        self.text(middle, first_y, name, "name")
        for index, line in enumerate(lines, start=1):
            self.text(middle, first_y + LINE_HEIGHT * index, line, "soft")
        return box

    def group(self, x: float, y: float, width: float, height: float, name: str) -> Box:
        """Adds a frame, with its name in the upper left corner. Add it before the boxes that it holds."""
        self.parts.append(f'<rect class="box group" x="{x}" y="{y}" width="{width}" height="{height}" rx="12"/>')
        self.text(x + 14, y + 22, name, "name left")
        return Box(x, y, width, height)

    def text(self, x: float, y: float, words: str, kind: str = "soft") -> None:
        """Adds words, their baseline at `y`."""
        self.parts.append(f'<text class="{kind}" x="{x:g}" y="{y:g}">{escape(words)}</text>')

    def arrow(
        self,
        points: list[tuple[float, float]],
        *lines: str,
        label_at: tuple[float, float] | None = None,
        is_dashed: bool = False,
        is_double: bool = False,
        on_group: bool = False,
    ) -> None:
        """Adds an arrow through points, with words at its middle.

        Args:
            points: Where it starts, bends and ends.
            lines: The words, a line each.
            label_at: Where the words are, if not at the middle of the longest stretch.
            is_dashed: Whether its line is broken, as for an answer.
            is_double: Whether it has a tip at both ends.
            on_group: Whether the words are on a group, and not on the paper.
        """
        path = "M" + " L".join(f"{x:g} {y:g}" for x, y in points)
        self.parts.append(f'<path class="line{" dashed" if is_dashed else ""}" d="{path}"/>')
        self._add_tip(points[-2], points[-1])
        if is_double:
            self._add_tip(points[1], points[0])
        x, y = label_at or _get_middle_of_longest(points)
        first_y = y - LINE_HEIGHT * (len(lines) - 1) / 2 + 4
        for index, line in enumerate(lines):
            self.text(x, first_y + LINE_HEIGHT * index, line, f"soft halo{' on-group' if on_group else ''}")

    def to_svg(self) -> str:
        """Writes the drawing, with no empty line, which would end it in a page of Markdown."""
        return "\n".join(
            [
                (
                    f'<svg class="drawing" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {self.width} {self.height}"'
                    f' width="{self.width}" height="{self.height}" role="img" aria-label="{escape(self.title)}">'
                ),
                STYLE,
                f'<rect class="paper" width="{self.width}" height="{self.height}" rx="12"/>',
                *self.parts,
                "</svg>\n",
            ]
        )

    def _add_tip(self, start: tuple[float, float], end: tuple[float, float]) -> None:
        """Adds the tip of an arrow that comes from `start` and ends at `end`."""
        (x1, y1), (x2, y2) = start, end
        length = ((x2 - x1) ** 2 + (y2 - y1) ** 2) ** 0.5
        dx, dy = (x2 - x1) / length, (y2 - y1) / length
        back_x, back_y = x2 - 9 * dx, y2 - 9 * dy
        corners = [(x2, y2), (back_x - 4.5 * dy, back_y + 4.5 * dx), (back_x + 4.5 * dy, back_y - 4.5 * dx)]
        self.parts.append(f'<path class="tip" d="M{" L".join(f"{x:.4g} {y:.4g}" for x, y in corners)}Z"/>')

    def _check_place(self, box: Box) -> None:
        """Refuses a box that leaves the drawing or lies on another."""
        if box.x < 0 or box.y < 0 or box.x + box.width > self.width or box.y + box.height > self.height:
            raise DrawingError(f"{self.name}: {box} leaves the drawing")
        for other in self.boxes:
            is_beside = box.x + box.width <= other.x or other.x + other.width <= box.x
            is_above = box.y + box.height <= other.y or other.y + other.height <= box.y
            if not is_beside and not is_above:
                raise DrawingError(f"{self.name}: {box} lies on {other}")


class Conversation:
    """A drawing of who tells whom what, one below the other.

    Args:
        name: What its file is called, without `.svg`.
        title: What it shows, for who cannot see it.
        speakers: Each speaker's kind of box, by their name.
        gap: How far apart the speakers are, in pixels.
        steps: How many messages and notes there will be.
    """

    STEP = 38
    TOP = 66

    def __init__(self, name: str, title: str, speakers: dict[str, str], gap: int, steps: int) -> None:
        width = gap * len(speakers)
        self.drawing = Drawing(name, title, width, self.TOP + self.STEP * steps + 16)
        self.gap = gap
        self.steps = steps
        self.step = 0
        self.places = {}
        box_width = min(gap - 24, 170)
        for index, (speaker, kind) in enumerate(speakers.items()):
            x = gap * (index + 0.5)
            self.places[speaker] = x
            bottom = self.drawing.height - 12
            self.drawing.parts.append(f'<path class="line dashed" d="M{x:g} 46 L{x:g} {bottom}"/>')
            self.drawing.box(x - box_width / 2, 12, box_width, 34, speaker, kind=kind)

    def say(self, speaker: str, listener: str, words: str, *, is_answer: bool = False, is_lost: bool = False) -> None:
        """Adds a message from one to another.

        Raises:
            DrawingError: If the words are wider than the way they have.
        """
        y = self._take_step()
        start, end = self.places[speaker], self.places[listener]
        way = abs(end - start)
        _check_width(self.drawing.name, words, SMALL_FONT_SIZE, way + PADDING)
        middle = (start + end) / 2
        if is_lost:
            self._add_lost(start, start + 0.8 * (end - start), y)
        else:
            self.drawing.arrow([(start, y), (end, y)], is_dashed=is_answer)
        self.drawing.text(middle, y - 7, words, "soft halo")

    def note(self, speaker: str, words: str) -> None:
        """Adds what someone does alone."""
        y = self._take_step()
        width = len(words) * SMALL_FONT_SIZE * CHARACTER_WIDTH + 2 * PADDING
        x = min(max(self.places[speaker] - width / 2, 4), self.drawing.width - width - 4)
        self.drawing.parts.append(
            f'<rect class="box group" x="{x:.4g}" y="{y - 19:g}" width="{width:.4g}" height="24" rx="6"/>'
        )
        self.drawing.text(x + width / 2, y - 3, words)

    def end(self) -> Drawing:
        """Gives the drawing.

        Raises:
            DrawingError: If it has fewer or more steps than it was made for.
        """
        if self.step != self.steps:
            raise DrawingError(f"{self.drawing.name}: has {self.step} steps, not {self.steps}")
        return self.drawing

    def _take_step(self) -> float:
        """Gives the height of the next message."""
        self.step += 1
        return self.TOP + self.STEP * (self.step - 0.4)

    def _add_lost(self, start: float, end: float, y: float) -> None:
        """Adds a line that ends in a cross, where its message got lost."""
        self.drawing.parts.append(
            f'<path class="line" d="M{start:g} {y:g} L{end:g} {y:g} m-6 -6 l12 12 m0 -12 l-12 12"/>'
        )


def _check_width(drawing: str, words: str, font_size: int, width: float) -> None:
    """Refuses words that a box of a width does not hold."""
    needed_width = len(words) * font_size * CHARACTER_WIDTH + PADDING
    if needed_width > width:
        raise DrawingError(f'{drawing}: "{words}" needs a width of {needed_width:.0f}')


def _get_middle_of_longest(points: list[tuple[float, float]]) -> tuple[float, float]:
    """Gives the middle of the longest stretch between two points that follow each other."""
    stretches = itertools.pairwise(points)
    (x1, y1), (x2, y2) = max(stretches, key=lambda ends: abs(ends[0][0] - ends[1][0]) + abs(ends[0][1] - ends[1][1]))
    return (x1 + x2) / 2, (y1 + y2) / 2
