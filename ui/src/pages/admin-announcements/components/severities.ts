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

import {
  CircleAlert,
  Info,
  type LucideIcon,
  TriangleAlert,
} from "lucide-react";
import type { Severity } from "@/lib/api/notices";

/** How grave an announcement can be, the least first. */
export const SEVERITIES: Record<Severity, SeverityInfo> = {
  info: { text: "Info", Icon: Info, color: "text-muted-foreground" },
  warning: { text: "Warning", Icon: TriangleAlert, color: "text-signal" },
  critical: { text: "Critical", Icon: CircleAlert, color: "text-destructive" },
};

interface SeverityInfo {
  text: string;
  Icon: LucideIcon;
  /** A class for the colour of the icon. */
  color: string;
}
