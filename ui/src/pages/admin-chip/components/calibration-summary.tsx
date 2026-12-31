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

import { DetailItem } from "@/components/ui/detail-item";
import { RecordTitle } from "@/components/ui/record-title";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import { getRecalibrationStatus } from "@/lib/api/calibrations";
import { formatSeconds } from "@/lib/time";
import { getDuration, type HistoryRow } from "./history-columns";
import { StepsList } from "./steps-list";

/** Shows a calibration with all its steps, in the panel at the side. */
export function CalibrationSummary({ recalibration }: Props) {
  const { name, started_at, error, nodes } = recalibration;
  const duration = getDuration(recalibration);

  return (
    <div className="grid gap-6">
      <RecordTitle kind="Calibration" name={name} />
      <dl className="grid gap-3 text-sm">
        <DetailItem label="Status">
          <StatusBadge status={getRecalibrationStatus(recalibration)} />
        </DetailItem>
        {started_at && (
          <DetailItem label="Started">
            <RelativeTime time={started_at} />
          </DetailItem>
        )}
        {duration !== undefined && (
          <DetailItem label="Duration">{formatSeconds(duration)}</DetailItem>
        )}
        {error && <DetailItem label="Error">{error}</DetailItem>}
      </dl>
      {nodes.length > 0 && (
        <section className="grid gap-2">
          <h3 className="text-sm font-medium">Steps</h3>
          <StepsList nodes={nodes} />
        </section>
      )}
    </div>
  );
}

interface Props {
  recalibration: HistoryRow;
}
