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

import { useEffect, useRef } from "react";
import { Button } from "@/components/ui/button";
import { CopyableCode } from "@/components/ui/copyable-code";
import { ErrorText } from "@/components/ui/error-text";
import type { Block, Span } from "@/lib/markdown";
import { getFolder, getName } from "@/lib/paths";
import { useRunPageStore } from "../run-page-state";
import { findTutorial, LEVELS, type Tutorial, TUTORIALS } from "../tutorials";
import { useNewFile } from "./use-new-file";

/** The tutorials by level, or the one that is open. */
export function TutorialsView({ projectId }: Props) {
  const { tutorialId, setTutorialId } = useRunPageStore();
  const tutorial = findTutorial(tutorialId);
  const ref = useRef<HTMLDivElement>(null);
  const shownRef = useRef(tutorial);

  useEffect(() => {
    if (tutorial === shownRef.current) return;
    shownRef.current = tutorial;
    ref.current!.scrollTop = 0;
    // what had the focus has gone with the page before
    if (document.activeElement === document.body) ref.current!.focus();
  }, [tutorial]);

  return (
    <div
      ref={ref}
      tabIndex={0}
      role="group"
      aria-label="Text"
      className="min-h-0 grow overflow-y-auto p-4 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
    >
      {tutorial ? (
        <TutorialText
          key={tutorial.id}
          tutorial={tutorial}
          projectId={projectId}
          onOpen={setTutorialId}
        />
      ) : (
        <TutorialList onOpen={setTutorialId} />
      )}
    </div>
  );
}

interface Props {
  projectId: string;
}

function TutorialList({ onOpen }: { onOpen: (id: string) => void }) {
  return (
    <div className="grid gap-5">
      {LEVELS.map((level) => (
        <section key={level} className="grid gap-1">
          <h3 className="text-sm font-medium text-muted-foreground first-letter:uppercase">
            {level}
          </h3>
          <ul>
            {TUTORIALS.filter((tutorial) => tutorial.level === level).map(
              ({ id, title }) => (
                <li key={id}>
                  <Button
                    variant="link"
                    className="h-auto whitespace-normal px-0 py-1 text-left"
                    onClick={() => onOpen(id)}
                  >
                    {title}
                  </Button>
                </li>
              ),
            )}
          </ul>
        </section>
      ))}
    </div>
  );
}

function TutorialText({ tutorial, projectId, onOpen }: TextProps) {
  return (
    <article className="grid max-w-prose grid-cols-1 gap-4 text-sm leading-relaxed">
      <header>
        <p className="text-xs text-muted-foreground first-letter:uppercase">
          {tutorial.level}
        </p>
        <h3 className="text-lg font-semibold">{tutorial.title}</h3>
      </header>
      {tutorial.blocks.map((block, place) => {
        const program = findProgram(block, tutorial);
        return program ? (
          <Program key={place} {...program} projectId={projectId} />
        ) : (
          <BlockView key={place} block={block} onOpen={onOpen} />
        );
      })}
    </article>
  );
}

interface TextProps {
  tutorial: Tutorial;
  projectId: string;
  /** Called with the tutorial that a link leads to. */
  onOpen: (id: string) => void;
}

/** A program to copy, or to open as a file of one's own. */
function Program({ name, qasm, projectId }: ProgramProps) {
  const creation = useNewFile(projectId);
  return (
    <div>
      <CopyableCode
        label={name}
        level="h5"
        code={qasm}
        action={
          <Button
            type="button"
            variant="outline"
            size="sm"
            aria-label={`Open ${name}`}
            // disabled, it would lose the focus
            aria-disabled={creation.isPending}
            className="aria-disabled:opacity-50"
            onClick={() => {
              if (!creation.isPending) creation.mutate({ path: name, qasm });
            }}
          >
            Open
          </Button>
        }
      />
      <p role="status" className="sr-only">
        {creation.data && `Opened ${creation.data.path}`}
      </p>
      <ErrorText error={creation.error} />
    </div>
  );
}

interface ProgramProps {
  name: string;
  qasm: string;
  projectId: string;
}

function BlockView({ block, onOpen }: BlockProps) {
  const show = (spans: Span[]) => <Line spans={spans} onOpen={onOpen} />;
  switch (block.kind) {
    case "heading":
      return <h4 className="pt-2 font-semibold">{show(block.spans)}</h4>;
    case "paragraph":
      return <p>{show(block.spans)}</p>;
    case "list":
      return (
        <ul className="grid list-disc gap-2 pl-5">
          {block.items.map((item, place) => (
            <li key={place}>{show(item)}</li>
          ))}
        </ul>
      );
    case "table": {
      const [head, ...rows] = block.rows;
      return (
        <div className="overflow-x-auto">
          <table className="w-full text-left [&_td]:px-2 [&_td]:py-1 [&_th]:px-2 [&_th]:py-1">
            <thead className="border-b">
              <tr>
                {head.map((cell, place) => (
                  <th key={place} scope="col" className="font-medium">
                    {show(cell)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((row, place) => (
                <tr key={place}>
                  {row.map((cell, place) => (
                    <td key={place}>{show(cell)}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
    }
  }
}

interface BlockProps {
  block: Block;
  onOpen: (id: string) => void;
}

function Line({ spans, onOpen }: LineProps) {
  return spans.map((span, place) => {
    switch (span.kind) {
      case "text":
        return span.text;
      case "code":
        return (
          <code
            key={place}
            className="rounded bg-muted px-1 py-0.5 text-xs [overflow-wrap:anywhere]"
          >
            {span.text}
          </code>
        );
      case "strong":
        return <strong key={place}>{span.text}</strong>;
      case "link":
        return (
          <button
            key={place}
            type="button"
            className="text-link underline underline-offset-4"
            onClick={() => onOpen(findTutorialId(span.address))}
          >
            {span.text}
          </button>
        );
    }
  });
}

interface LineProps {
  spans: Span[];
  onOpen: (id: string) => void;
}

/** The program that a paragraph stands for: one that is a link to it and nothing else. */
function findProgram(block: Block, { programs }: Tutorial) {
  if (block.kind !== "paragraph" || block.spans.length !== 1) return;
  const [span] = block.spans;
  if (span.kind !== "link" || !(span.address in programs)) return;
  return { name: span.address, qasm: programs[span.address] };
}

/** The folder in an address like `../5-pulse/README.md`. */
function findTutorialId(address: string): string {
  return getName(getFolder(address));
}
