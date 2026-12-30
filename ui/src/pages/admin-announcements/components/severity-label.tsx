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

import type { Severity } from "@/lib/api/notices";
import { cn } from "@/lib/utils";
import { SEVERITIES } from "./severities";

/** Says how grave an announcement is, with an icon. */
export function SeverityLabel({ severity }: Props) {
  const { text, Icon, color } = SEVERITIES[severity];
  return (
    <span className="inline-flex items-center gap-2">
      <Icon className={cn("h-4 w-4", color)} aria-hidden />
      {text}
    </span>
  );
}

interface Props {
  severity: Severity;
}
