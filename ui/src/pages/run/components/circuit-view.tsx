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

import type { Text } from "@codemirror/state";
import { useParentSize } from "@visx/responsive";
import { useEffect, useRef, useState } from "react";
import { ErrorText } from "@/components/ui/error-text";
import { useAppStore } from "@/lib/app-state";
import { watchFiles } from "@/lib/api/events";
import type { ProjectFile } from "@/lib/api/files";
import { getName } from "@/lib/paths";
import {
  type Drawing,
  type DrawingOptions,
  drawCircuit,
} from "@/lib/qasm/draw-circuit";
import {
  findIncludedFiles,
  findIncludedNames,
  insertIncludedFiles,
} from "@/lib/qasm/includes";
import { cn } from "@/lib/utils";

/** How long nobody types before the circuit is drawn again, in milliseconds. */
const PAUSE = 300;

/**
 * The circuit of a file, drawn again as one types. While the file has a mistake, the last circuit stays, dimmed. Where there is
 * none, it says why.
 */
export function CircuitView(props: Props) {
  const { parentRef, width } = useParentSize({ debounceTime: 100 });
  const isDark = useAppStore(({ isDark }) => isDark);
  const { drawing, isOutdated, error } = useDrawing(props, isDark, width);
  const name = getName(props.file.path);

  return (
    <div
      // a long circuit is scrolled with the keyboard too
      tabIndex={0}
      role="group"
      aria-label="Drawing"
      className="min-h-0 grow overflow-auto p-3 [scrollbar-gutter:stable] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
    >
      <div ref={parentRef}>
        <ErrorText error={error} />
        {drawing && "svg" in drawing && (
          <SvgImage
            svg={drawing.svg}
            label={isOutdated ? `${name}, outdated` : name}
            className={cn("transition-opacity", isOutdated && "opacity-40")}
          />
        )}
        <p
          role="status"
          // the editor tells of a mistake itself
          aria-live={
            drawing && "reason" in drawing && drawing.isMistake
              ? "off"
              : "polite"
          }
          className="text-sm text-muted-foreground first-letter:uppercase"
        >
          {drawing && "reason" in drawing && drawing.reason}
        </p>
      </div>
    </div>
  );
}

interface Props {
  file: ProjectFile;
  /** What is in it now. */
  doc: Text;
  /** All files of its project, which it may include. */
  allFiles: ProjectFile[];
  /** Reads one of them by its path, if it is there. */
  readFile: (path: string) => Promise<string | undefined>;
}

interface Shown {
  drawing: Drawing | null;
  /** The program of the last circuit, if what came after it was a mistake, or is this circuit itself. */
  lastGood: string | null;
  isOutdated: boolean;
  error: Error | null;
}

/** Draws a file after each pause in typing, and once the width, the theme or another file of the project changes. */
function useDrawing(props: Props, isDark: boolean, width: number): Shown {
  const [shown, setShown] = useState<Shown>({
    drawing: null,
    lastGood: null,
    isOutdated: false,
    error: null,
  });
  const isFirstRef = useRef(true);
  const lastGoodRef = useRef<string | null>(null);
  const propsRef = useRef(props);
  propsRef.current = props;
  const { file, doc, allFiles } = props;
  const changes = useChangesOfOthers(file.id);

  useEffect(() => {
    // it is not in the page yet
    if (!width) return;
    let isLate = false;
    async function draw() {
      isFirstRef.current = false;
      const options = { isDark, width };
      const next = await drawFile(
        propsRef.current,
        lastGoodRef.current,
        options,
      );
      if (isLate) return;
      lastGoodRef.current = next.lastGood;
      setShown(next);
    }
    const pause = setTimeout(draw, isFirstRef.current ? 0 : PAUSE);
    return () => {
      isLate = true;
      clearTimeout(pause);
    };
  }, [doc, file.path, allFiles, changes, isDark, width]);

  return shown;
}

/** Counts the changes in all files but one, as it may include them. */
function useChangesOfOthers(fileId: string): number {
  const [changes, setChanges] = useState(0);
  useEffect(
    () =>
      watchFiles((event) => {
        const isOther = event.kind === "file" && event.id !== fileId;
        if (isOther || event.kind === "everything")
          setChanges((changes) => changes + 1);
      }),
    [fileId],
  );
  return changes;
}

/** Draws a file, or the last good circuit if the file has a mistake or cannot be read. */
async function drawFile(
  props: Props,
  lastGood: string | null,
  options: DrawingOptions,
): Promise<Shown> {
  let error: Error | null = null;
  try {
    const qasm = await joinFiles(props);
    const drawing = await drawCircuit(qasm, options);
    const isMistake = "reason" in drawing && drawing.isMistake;
    if (!isMistake || lastGood === null) {
      const isGood = "svg" in drawing;
      return {
        drawing,
        lastGood: isGood ? qasm : null,
        isOutdated: false,
        error,
      };
    }
  } catch (failure) {
    error = failure as Error;
  }
  try {
    const drawing = lastGood && (await drawCircuit(lastGood, options));
    return { drawing: drawing || null, lastGood, isOutdated: true, error };
  } catch (failure) {
    return {
      drawing: null,
      lastGood,
      isOutdated: true,
      error: failure as Error,
    };
  }
}

/** Reads a circuit with the files that it includes in it. */
async function joinFiles({ file, doc, readFile }: Props): Promise<string> {
  const qasm = doc.toString();
  const files = await findIncludedFiles(file.path, qasm, readFile);
  const joined = insertIncludedFiles(qasm, files);
  const [missing] = findIncludedNames(joined);
  if (missing) throw new Error(`“${missing}” is not there`);
  return joined;
}

/** Puts an SVG element in the page, as one picture to a screen reader. */
function SvgImage({ svg, label, className }: SvgImageProps) {
  const hostRef = useRef<HTMLDivElement>(null);
  useEffect(() => hostRef.current!.replaceChildren(svg), [svg]);
  return (
    <div ref={hostRef} role="img" aria-label={label} className={className} />
  );
}

interface SvgImageProps {
  svg: SVGElement;
  label: string;
  className?: string;
}
