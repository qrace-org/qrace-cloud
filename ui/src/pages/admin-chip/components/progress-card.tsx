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

import { useQuery } from "@tanstack/react-query";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { formatNode, getRecalibrationsQuery } from "@/lib/api/calibrations";
import type { Device } from "@/lib/api/devices";
import { StepsList } from "./steps-list";

/** Shows how far the calibration of a chip that is under way has come, if there is one. */
export function ProgressCard({ device }: Props) {
  const { data = [] } = useQuery(getRecalibrationsQuery(device.name));
  const nodes = data.find(({ status }) => status === "started")?.nodes ?? [];
  if (nodes.length === 0) return null;

  const begun = nodes.filter(({ status }) => status !== "scheduled");
  const current = nodes.find(({ status }) => status === "started");
  const ended = begun.length - (current ? 1 : 0);

  return (
    <Card>
      <CardHeader>
        <CardTitle>Calibration progress</CardTitle>
      </CardHeader>
      <CardContent className="grid gap-4">
        <div className="grid gap-2 text-sm">
          <p>
            Step {Math.max(begun.length, 1)} of {nodes.length}
            {current && ` · ${formatNode(current.name)}`}
          </p>
          <div
            role="progressbar"
            aria-label="Calibration progress"
            aria-valuenow={ended}
            aria-valuemax={nodes.length}
            className="h-2 overflow-hidden rounded-full bg-muted"
          >
            <div
              className="h-full bg-primary transition-all"
              style={{ width: `${(ended / nodes.length) * 100}%` }}
            />
          </div>
        </div>
        <StepsList nodes={nodes} className="gap-x-8 lg:columns-2" />
      </CardContent>
    </Card>
  );
}

interface Props {
  device: Device;
}
