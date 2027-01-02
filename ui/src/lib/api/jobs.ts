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
import { client, CloudError } from "./client";
import { createVersion, type FileAddress, type OpenFileVersion } from "./files";
import type { components } from "./schema";
import { findNextSkip, LIMIT } from "./whole-list";

type Schemas = components["schemas"];
export type Job = Schemas["Job"];
export type JobResult = Schemas["JobResult"];
export type Fault = Schemas["Fault"];

const ESTIMATE_MILLISECONDS = 30_000;

/** A circuit in OpenQASM 3, and how to run it. */
export interface Run {
  /** The name of the chip. */
  chip: string;
  name: string;
  qasm: string;
  /** The text of each file that it includes, by the name it is included as. */
  includes?: Record<string, string>;
  shots: number;
}

/** Circuits that a chip would not run, so there is no job of them. */
export class FaultyCircuitError extends Error {
  /** @param faults - what is wrong with them, one at least */
  constructor(readonly faults: Fault[]) {
    super(faults[0].message);
  }
}

/** One's jobs for a project, the newest first, as far as a page has asked for them. The cloud tells of a change to any key here that begins with "jobs". */
export function getJobsQuery(projectId: string) {
  return infiniteQueryOptions({
    queryKey: ["jobs", { projectId }],
    queryFn: async ({ pageParam: skip }) => {
      const { data } = await client.GET("/jobs", {
        params: { query: { project_id: projectId, skip, limit: LIMIT } },
      });
      return data!.data as Job[];
    },
    initialPageParam: 0,
    getNextPageParam: findNextSkip,
    select: ({ pages }) => pages.flat(),
  });
}

/** A job, with what it measured. */
export function getJobQuery(id: string) {
  return queryOptions({
    queryKey: ["jobs", id],
    queryFn: async () => {
      const { data } = await client.GET("/jobs/{id}", {
        params: { path: { id } },
      });
      return data!;
    },
  });
}

/** When a job that waits is likely to start. What comes before it changes without an event, so it is asked for again now and then. */
export function getEstimateQuery({ job_id: id, status }: Job) {
  return queryOptions({
    queryKey: ["jobs", id, "estimate"],
    queryFn: async () => {
      const { data } = await client.GET("/jobs/{id}/estimate", {
        params: { path: { id } },
      });
      return data!;
    },
    enabled: status === "pending",
    refetchInterval: ESTIMATE_MILLISECONDS,
  });
}

/**
 * Runs a circuit in a new job, if the chip would run it.
 *
 * @param run - the circuit
 * @param projectId - the project whose time it takes
 * @param fileId - the file that the circuit is in, whose version the job then names
 * @returns the id of the job
 * @throws FaultyCircuitError if the chip would not run it
 */
export async function createJob(
  run: Run,
  projectId: string,
  fileId?: string,
): Promise<string> {
  const params = {
    circuits: [{ name: run.name, qasm: run.qasm, includes: run.includes }],
    shots: run.shots,
    meas_level: 2,
    meas_return: "single",
  };
  const faults = await findFaults(run.chip, projectId, params);
  if (faults.length > 0) throw new FaultyCircuitError(faults);
  const version = fileId
    ? await tryToCreateVersion({ projectId, fileId })
    : undefined;
  // another member may have written in it just now, and what runs is what was checked
  const isSame = version?.content === run.qasm;

  const { data } = await client.POST("/jobs", {
    body: {
      device: run.chip,
      project_id: projectId,
      file_version_id: isSame ? version.id : undefined,
    },
  });
  const { job_id, access_token } = data!;
  try {
    await sendCircuits(access_token, { job_id, params });
  } catch (error) {
    // or it would wait for its circuits, and take the place of another
    await cancelJob(job_id).catch(() => undefined);
    throw error;
  }
  return job_id;
}

/** Gets the circuits of a job, as they were sent. A program may have left something out. */
export async function getRuns(job: Job): Promise<Run[]> {
  const { data } = await client.GET("/jobs/{id}/circuits", {
    params: { path: { id: job.job_id } },
  });
  const { params } = data as unknown as SentFile;
  return params.circuits.map(({ name = "", qasm = "", includes }) => ({
    chip: job.device,
    name,
    qasm,
    includes,
    shots: params.shots ?? NaN,
  }));
}

/** Cancels a job that has not ended. */
export async function cancelJob(id: string) {
  await client.POST("/jobs/{id}/cancel", {
    params: { path: { id } },
    body: {},
  });
}

/** Deletes a job, with what it measured. */
export async function deleteJob(id: string) {
  await client.DELETE("/jobs/{id}", { params: { path: { id } } });
}

/** The name of a job's first circuit, or a part of its id while there is none. */
export function getJobName({ circuit_name, job_id }: Job): string {
  return circuit_name || job_id.slice(0, 8);
}

/** Whether a job waits or runs. */
export function isOpen({ status }: Job): boolean {
  return status === "pending" || status === "executing";
}

/** The file that a job's circuits are sent in. */
interface CircuitsFile {
  job_id: string;
  params: Params;
}

/** The same as a program sent it, which may have left out what made its job fail. */
interface SentFile {
  params: { circuits: Partial<Params["circuits"][number]>[]; shots?: number };
}

interface Params {
  circuits: Pick<Run, "name" | "qasm" | "includes">[];
  shots: number;
}

/** Keeps what a file is as a version, unless there is no room for it: then a job runs without naming one. */
async function tryToCreateVersion(
  address: FileAddress,
): Promise<OpenFileVersion | undefined> {
  try {
    return await createVersion(address);
  } catch (error) {
    if (error instanceof CloudError && error.status === 409) return undefined;
    throw error;
  }
}

async function findFaults(
  chip: string,
  projectId: string,
  params: Params,
): Promise<Fault[]> {
  const { data } = await client.POST("/devices/{name}/check", {
    params: { path: { name: chip } },
    body: { project_id: projectId, params: params as never },
  });
  return data!.faults;
}

async function sendCircuits(token: string, file: CircuitsFile) {
  await client.POST("/uploads", {
    headers: { Authorization: `Bearer ${token}` },
    body: { upload_file: JSON.stringify(file) },
    bodySerializer: ({ upload_file }) => {
      const form = new FormData();
      const content = new Blob([upload_file], { type: "application/json" });
      form.append("upload_file", content, "circuits.json");
      return form;
    },
  });
}
