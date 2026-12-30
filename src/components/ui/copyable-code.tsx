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


import { useState } from "react";
import { Button } from "@/components/ui/button";

/** A text to take elsewhere, with a button that copies it. */
export function CopyableCode({ label, code, onCopy }: Props) {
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
        <h3 className="text-sm font-medium">{label}</h3>
        {/* a browser has no clipboard for a page that came without encryption */}
        {navigator.clipboard && (
          <Button
            type="button"
            variant="outline"
            size="sm"
            aria-label={`Copy: ${label}`}
            onClick={copy}
          >
            {result === "copied" ? "Copied" : "Copy"}
          </Button>
        )}
      </div>
      <pre className="select-all whitespace-pre-wrap break-all rounded-md border bg-muted p-3 text-xs">
        {code}
      </pre>
      {/* the name of a button that changes is not read out */}
      <p
        role="status"
        className={result === "refused" ? "text-sm text-destructive" : "sr-only"}
      >
        {result === "copied" && "Copied"}
        {result === "refused" &&
          "The browser did not allow it. Select the text above and copy it yourself."}
      </p>
    </section>
  );
}

interface Props {
  label: string;
  code: string;
  /** Called once it is copied. */
  onCopy?: () => void;
}
