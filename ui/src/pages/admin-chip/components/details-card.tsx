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
import { Link } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { DetailItem } from "@/components/ui/detail-item";
import { RelativeTime } from "@/components/ui/relative-time";
import { RunnerVersion } from "@/components/ui/runner-version";
import { type Device, getCalibrationQuery } from "@/lib/api/devices";

/** Says how a chip is, and leads to its parameters. */
export function DetailsCard({ device }: Props) {
  const { data: calibration } = useQuery(getCalibrationQuery(device.name));

  return (
    <Card>
      <CardHeader>
        <CardTitle>Details</CardTitle>
      </CardHeader>
      <CardContent className="grid gap-6">
        <dl className="grid gap-3 text-sm">
          {!device.is_online && device.last_online && (
            <DetailItem label="Last online">
              <RelativeTime time={device.last_online} />
            </DetailItem>
          )}
          <DetailItem label="Queue">
            {device.waiting_jobs} {device.waiting_jobs === 1 ? "job" : "jobs"}
          </DetailItem>
          <DetailItem label="Calibrated">
            {calibration ? (
              <RelativeTime time={calibration.last_calibrated} />
            ) : (
              "–"
            )}
          </DetailItem>
          <DetailItem label="Qubits">{device.number_of_qubits}</DetailItem>
          <DetailItem label="Version">{device.version || "–"}</DetailItem>
          <DetailItem label="Runner">
            <RunnerVersion version={device.runner_version} />
          </DetailItem>
        </dl>
        <Button variant="outline" size="sm" asChild>
          <Link to={`/chips/${encodeURIComponent(device.name)}`}>
            Parameters
          </Link>
        </Button>
      </CardContent>
    </Card>
  );
}

interface Props {
  device: Device;
}
