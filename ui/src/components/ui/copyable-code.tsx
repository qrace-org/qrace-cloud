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

import { Check, Copy } from "lucide-react";
import { type ReactNode, useState } from "react";
import { IconButton } from "@/components/ui/button";
import { InfoTooltip } from "@/components/ui/info-tooltip";

/** A text to take elsewhere, with an icon that copies it. */
export function CopyableCode({
  label,
  level: Heading = "h3",
  info,
  code,
  onCopy,
  action,
}: Props) {
  const [result, setResult] = useState<"copied" | "refused">();

  async function copy() {
    try {
      await navigator.clipboard.writeText(code);
    } catch {
      setResult("refused");
      return;
    }
    setResult("copied");
    onCopy?.();
  }

  return (
    <section className="grid gap-2">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-1.5">
          <Heading className="text-sm font-medium">{label}</Heading>
          {info && <InfoTooltip label={label}>{info}</InfoTooltip>}
        </div>
        <div className="flex items-center gap-1">
          {/* a browser has no clipboard for a page that came without encryption */}
          {navigator.clipboard && (
            <IconButton
              type="button"
              variant="ghost"
              className="h-8 w-8"
              Icon={result === "copied" ? Check : Copy}
              tooltip={result === "copied" ? "Copied" : "Copy"}
              aria-label={`Copy: ${label}`}
              onClick={copy}
            />
          )}
          {action}
        </div>
      </div>
      <pre className="select-all whitespace-pre-wrap [overflow-wrap:anywhere] rounded-md border bg-muted p-3 text-xs">
        {code}
      </pre>
      {/* the name of a button that changes is not read out */}
      <p
        role="status"
        className={
          result === "refused" ? "text-sm text-destructive" : "sr-only"
        }
      >
        {result === "copied" && "Copied"}
        {result === "refused" && "Copy failed"}
      </p>
    </section>
  );
}

interface Props {
  label: string;
  /** The level of the label among the headings of the page. */
  level?: "h3" | "h5";
  /** What someone could not know of it, for a tooltip beside the label. */
  info?: string;
  code: string;
  /** Called once it is copied. */
  onCopy?: () => void;
  /** What else one may do with it, beside the icon. */
  action?: ReactNode;
}
