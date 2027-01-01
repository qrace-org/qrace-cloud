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

import { infiniteQueryOptions, queryOptions } from "@tanstack/react-query";
import type { Status } from "@/components/ui/status-badge";
import { client } from "./client";
import type { components } from "./schema";
import { findNextSkip, LIMIT } from "./whole-list";

export type Recalibration = components["schemas"]["Recalibration"];
export type RecalibrationNode = components["schemas"]["RecalibrationNode"];
export type RecalibrationResult =
  components["schemas"]["RecalibrationResult"];
export type Recipe = components["schemas"]["Recipe"];
export type Schedule = components["schemas"]["Schedule"];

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
 * The calibrations of a chip, that are to come, under way or over, the last first, as far as a page has asked for them. No event
 * tells that one begins or ends, so they are asked for again when that is due.
 */
export function getRecalibrationsQuery(device: string) {
  return infiniteQueryOptions({
    queryKey: ["devices", device, "recalibrations"],
    queryFn: async ({ pageParam: skip }) => {
      const { data } = await client.GET("/devices/{name}/recalibrations", {
        params: { path: { name: device }, query: { skip, limit: LIMIT } },
      });
      return data!.data;
    },
    initialPageParam: 0,
    getNextPageParam: findNextSkip,
    select: ({ pages }) => pages.flat(),
    refetchInterval: ({ state }) => {
      if (state.error) return false;
      const recalibrations = state.data?.pages.flat();
      if (recalibrations?.some(isUnderWay)) return MIN_REFETCH_MILLISECONDS;
      return getMillisecondsUntil(recalibrations?.map(getNextTime));
    },
  });
}

/** The steps of a calibration, in order, asked for again until each has ended. */
export function getNodesQuery(device: string, { id, status }: Recalibration) {
  return queryOptions({
    queryKey: ["devices", device, "recalibrations", id, "nodes"],
    queryFn: async () => {
      const { data } = await client.GET(
        "/devices/{name}/recalibrations/{id}/nodes",
        { params: { path: { name: device, id } } },
      );
      return data!;
    },
    refetchInterval: ({ state }) =>
      (status === "started" || state.data?.some(isToEnd)) &&
      MIN_REFETCH_MILLISECONDS,
  });
}

/** What a step of a calibration that has ended found of each qubit or coupler. */
export function getResultsQuery(device: string, id: string, place: number) {
  return queryOptions({
    queryKey: ["devices", device, "recalibrations", id, "results", place],
    queryFn: async () => {
      const { data } = await client.GET(
        "/devices/{name}/recalibrations/{id}/nodes/{place}/results",
        { params: { path: { name: device, id, place } } },
      );
      return data!;
    },
    staleTime: Infinity,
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
  return getRunStatus(recalibration.status);
}

/** What the pages call the state of a calibration or of one of its steps. */
export function getRunStatus(
  status: Recalibration["status"] | RecalibrationNode["status"],
): Status {
  return STATUSES[status];
}

/** The seconds that a calibration took, if it has ended. */
export function getRecalibrationDuration({
  started_at,
  ended_at,
}: Recalibration): number | undefined {
  if (!started_at || !ended_at) return undefined;
  return (Date.parse(ended_at) - Date.parse(started_at)) / 1000;
}

/** What people know a calibration by, which is the label of its recipe. */
export function getRecalibrationName(
  { recipe }: Recalibration,
  recipes: Recipe[] = [],
): string {
  if (!recipe) return "Full";
  return recipes.find(({ name }) => name === recipe)?.label ?? recipe;
}

function isUnderWay({ status }: Recalibration): boolean {
  return status === "started";
}

/** Whether a step has yet to end. */
function isToEnd({ status }: RecalibrationNode): boolean {
  return status === "started" || status === "scheduled";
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
