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

import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { ErrorText } from "@/components/ui/error-text";
import { RelativeTime } from "@/components/ui/relative-time";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import {
  getRecalibrationsQuery,
  getRecipesQuery,
  type Recalibration,
  type Recipe,
  runRecipe,
  setSchedule,
} from "@/lib/api/calibrations";
import type { Device } from "@/lib/api/devices";
import { formatCalibrationName } from "@/lib/calibration-names";
import { formatSeconds } from "@/lib/time";
import { RunButton } from "./run-button";
import { SchedulePanel } from "./schedule-panel";

/** Lists the calibrations that a chip can do, and when each comes next. */
export function ScheduleCard({ device }: Props) {
  const { name } = device;
  const recalibrations = useInfiniteQuery(getRecalibrationsQuery(name));
  const recipes = useQuery(getRecipesQuery(name));
  const full = findFull(recalibrations.data ?? []);
  const next = full?.status === "scheduled" ? full.due_at : null;

  return (
    <Card>
      <CardHeader>
        <CardTitle>Calibration schedule</CardTitle>
      </CardHeader>
      <CardContent className="grid grid-cols-1 gap-4">
        <ErrorText error={recalibrations.error ?? recipes.error} />
        <div className="overflow-hidden rounded-lg border border-border/80">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Name</TableHead>
                <TableHead>Steps</TableHead>
                <TableHead>Interval</TableHead>
                <TableHead>Next</TableHead>
                <TableHead>
                  <span className="sr-only">Actions</span>
                </TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {/* only if it is known, or what one changes could delete it */}
              {recalibrations.data && (
                <CalibrationRow
                  name="Full"
                  steps="All"
                  interval={full?.interval}
                  next={next}
                >
                  <SchedulePanel
                    device={device}
                    interval={full?.interval}
                    next={next}
                  />
                  <RunButton
                    name="Full"
                    device={device}
                    isScheduled={!!next}
                    // 0 for once, or a chip without a schedule would get one
                    onRun={() =>
                      setSchedule(name, { interval: full?.interval ?? 0 })
                    }
                  />
                </CalibrationRow>
              )}
              {recipes.data?.map((recipe) => (
                <CalibrationRow
                  key={recipe.name}
                  name={recipe.label}
                  steps={writeSteps(recipe)}
                  interval={recipe.interval}
                  next={recipe.next_run_at}
                >
                  <RunButton
                    name={recipe.label}
                    device={device}
                    onRun={() => runRecipe(name, recipe.name)}
                  />
                </CalibrationRow>
              ))}
            </TableBody>
          </Table>
        </div>
      </CardContent>
    </Card>
  );
}

interface Props {
  device: Device;
}

function CalibrationRow({
  name,
  steps,
  interval,
  next,
  children,
}: CalibrationRowProps) {
  return (
    <TableRow>
      <TableCell className="font-medium">{name}</TableCell>
      <TableCell className="text-muted-foreground first-letter:uppercase">
        {steps}
      </TableCell>
      <TableCell className="whitespace-nowrap">
        {interval ? formatSeconds(interval) : "Manual"}
      </TableCell>
      <TableCell className="whitespace-nowrap">
        {next ? <RelativeTime time={next} /> : "–"}
      </TableCell>
      <TableCell className="whitespace-nowrap py-1 text-right">
        {children}
      </TableCell>
    </TableRow>
  );
}

interface CalibrationRowProps {
  name: string;
  steps: string;
  /** In seconds. Nothing if it comes only when somebody asks for it. */
  interval?: number | null;
  next?: string | null;
  /** Its buttons. */
  children: ReactNode;
}

/** The calibration of the whole chip that comes next, or else the one under way. */
function findFull(recalibrations: Recalibration[]): Recalibration | undefined {
  const isOfFull = (wanted: string) => (one: Recalibration) =>
    !one.recipe && one.status === wanted;
  return (
    recalibrations.find(isOfFull("scheduled")) ??
    recalibrations.find(isOfFull("started"))
  );
}

function writeSteps({ nodes }: Recipe): string {
  return nodes.map(formatCalibrationName).join(", ");
}
