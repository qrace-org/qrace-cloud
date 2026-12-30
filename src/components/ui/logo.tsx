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


import { cn } from "@/lib/utils";

/** The logo of qrace, with its name beside it. */
export function Logo({ isNameShown = true, className }: Props) {
  return (
    <span className={cn("flex items-center gap-3", className)}>
      <img
        src="/logo.svg"
        alt={isNameShown ? "" : "qrace"}
        className="h-9 w-9 shrink-0"
      />
      {isNameShown && (
        <span className="font-display text-xl font-semibold tracking-tight">
          qrace
        </span>
      )}
    </span>
  );
}

interface Props {
  isNameShown?: boolean;
  className?: string;
}
