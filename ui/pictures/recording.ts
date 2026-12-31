// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Locator, Page } from "@playwright/test";

const CURSOR = `<svg id="cursor" width="24" height="24" viewBox="0 0 24 24">
  <path d="M4 2v17l5-5 3 7 3-1-3-7h7z" fill="#000" stroke="#fff" stroke-width="1.5" />
</svg>`;
// few colours, and no dots in place of the others, so that it stays small
const FILTER =
  "split[a][b];[a]palettegen=max_colors=96:stats_mode=diff[colors];[b][colors]paletteuse=dither=none:diff_mode=rectangle";

/** An animated picture of what someone does on a page, made of pictures that each stay for a while. It needs ffmpeg. */
export class Recording {
  private readonly page: Page;
  private readonly folder = mkdtempSync(join(tmpdir(), "qrace-recording-"));
  private readonly frames: { path: string; seconds: number }[] = [];
  /** Where the cursor is, once it has clicked something. */
  private cursor?: { x: number; y: number };

  constructor(page: Page) {
    this.page = page;
  }

  /** Adds the page as it is now. */
  async add(seconds: number) {
    await this.drawCursor();
    const path = join(this.folder, `${this.frames.length}.png`);
    await this.page.screenshot({ path, scale: "css" });
    await this.page.evaluate(() => document.getElementById("cursor")?.remove());
    this.frames.push({ path, seconds });
  }

  /** Moves to an element, adds the page, and clicks. */
  async click(target: Locator) {
    await target.scrollIntoViewIfNeeded();
    const box = (await target.boundingBox())!;
    this.cursor = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    await this.add(0.8);
    await target.click();
  }

  /** Writes the animated picture. */
  save(path: string) {
    const lines = [];
    for (const { path, seconds } of this.frames) {
      lines.push(`file '${path}'`, `duration ${seconds}`);
    }
    // ffmpeg leaves out how long the last one stays, unless it comes again
    lines.push(`file '${this.frames[this.frames.length - 1].path}'`);
    const list = join(this.folder, "frames.txt");
    writeFileSync(list, lines.join("\n"));
    const input = ["-f", "concat", "-safe", "0", "-i", list];
    const output = ["-vf", FILTER, "-fps_mode", "vfr", path];
    execFileSync("ffmpeg", ["-loglevel", "error", "-y", ...input, ...output]);
    rmSync(this.folder, { recursive: true });
  }

  /** Draws the cursor, which pictures of a page do not have. */
  private async drawCursor() {
    if (!this.cursor) return;
    await this.page.evaluate(
      ({ svg, x, y }) => {
        document.body.insertAdjacentHTML("beforeend", svg);
        const cursor = document.getElementById("cursor")!;
        // the policy of the pages allows no style in the text of an element
        Object.assign(cursor.style, {
          position: "fixed",
          left: `${x}px`,
          top: `${y}px`,
          zIndex: "9999",
          pointerEvents: "none",
        });
      },
      { svg: CURSOR, ...this.cursor },
    );
  }
}
