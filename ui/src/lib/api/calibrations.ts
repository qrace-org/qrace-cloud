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

import { queryOptions } from "@tanstack/react-query";
import type { Status } from "@/components/ui/status-badge";
import { client } from "./client";
import type { components } from "./schema";

export type Recalibration = components["schemas"]["Recalibration"];
export type RecalibrationNode = components["schemas"]["RecalibrationNode"];
export type Recipe = components["schemas"]["Recipe"];
export type Schedule = components["schemas"]["Schedule"];

// the most that a cloud gives at once
const LIMIT = 200;
const MIN_REFETCH_MILLISECONDS = 5_000;
const MAX_REFETCH_MILLISECONDS = 3_600_000;
const STATUSES: Record<string, Status> = {
  scheduled: "scheduled",
  started: "executing",
  finished: "successful",
  failed: "failed",
  cancelled: "cancelled",
  skipped: "skipped",
};

/**
 * The calibrations of a chip, that are to come, under way or over, the last first. No event tells that one begins or ends,
 * so it is asked for again when that is due.
 */
export function getRecalibrationsQuery(device: string) {
  return queryOptions({
    queryKey: ["devices", device, "recalibrations"],
    queryFn: async () => {
      const { data } = await client.GET("/devices/{name}/recalibrations", {
        params: { path: { name: device }, query: { limit: LIMIT } },
      });
      return data!.data;
    },
    refetchInterval: ({ state }) => {
      if (state.error) return false;
      if (state.data?.some(isUnderWay)) return MIN_REFETCH_MILLISECONDS;
      return getMillisecondsUntil(state.data?.map(getNextTime));
    },
  });
}

/** The parts of a whole calibration that a chip can do on their own, asked for again when one is due. */
export function getRecipesQuery(device: string) {
  return queryOptions({
    queryKey: ["devices", device, "recipes"],
    queryFn: async () => {
      const { data } = await client.GET("/devices/{name}/recipes", {
        params: { path: { name: device } },
      });
      return data!;
    },
    refetchInterval: ({ state }) =>
      !state.error &&
      getMillisecondsUntil(state.data?.map(({ next_run_at }) => next_run_at)),
  });
}

/** Says when a chip is calibrated as a whole, instead of what was said before. */
export async function setSchedule(device: string, schedule: Schedule) {
  await client.PUT("/devices/{name}/recalibration-schedule", {
    params: { path: { name: device } },
    body: schedule,
  });
}

/** Has a chip calibrated as a whole no more, until somebody says when again. */
export async function deleteSchedule(device: string) {
  await client.DELETE("/devices/{name}/recalibration-schedule", {
    params: { path: { name: device } },
  });
}

/** Has a chip do a part of a calibration as soon as it has no jobs. */
export async function runRecipe(device: string, recipe: string) {
  await client.POST("/devices/{name}/recipes/{recipe}/run", {
    params: { path: { name: device, recipe } },
  });
}

/** Stops a calibration that is under way, or takes back one that waits. */
export async function cancelRecalibration(device: string, id: string) {
  await client.POST("/devices/{name}/recalibrations/{id}/cancel", {
    params: { path: { name: device, id } },
  });
}

/** Whether somebody asked for a calibration that waits for the chip to have no jobs. */
export function isWaiting({
  status,
  due_at,
  interval,
}: Recalibration): boolean {
  const isDue = !!due_at && Date.parse(due_at) <= Date.now();
  return status === "scheduled" && !interval && isDue;
}

export function getRecalibrationStatus(recalibration: Recalibration): Status {
  if (isWaiting(recalibration)) return "pending";
  return STATUSES[recalibration.status];
}

/** How a step of a calibration goes, as the pages show it. */
export function getNodeStatus({ status }: RecalibrationNode): Status {
  return STATUSES[status];
}

/** Writes the name of a step of a calibration for people. */
export function formatNode(name: string): string {
  return name.replace(/_/g, " ");
}

function isUnderWay({ status }: Recalibration): boolean {
  return status === "started";
}

function getNextTime({ status, due_at }: Recalibration) {
  return status === "scheduled" ? due_at : null;
}

/** How long to wait before asking again for what comes at the first of some times, or false if there is none. */
function getMillisecondsUntil(times: (string | null | undefined)[] = []) {
  const waits = times
    .filter((time) => !!time)
    .map((time) => Date.parse(time!) - Date.now());
  if (waits.length === 0) return false;
  const wait = Math.max(Math.min(...waits), MIN_REFETCH_MILLISECONDS);
  return Math.min(wait, MAX_REFETCH_MILLISECONDS);
}
