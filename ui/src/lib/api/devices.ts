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
import { client, isMissing } from "./client";
import type { components } from "./schema";
import { getWholeList } from "./whole-list";

export type Device = components["schemas"]["Device"];
/** What makes a computer the runner of a chip, once. */
export type Registration = components["schemas"]["CreatedRegistration"];
export type Measurement = components["schemas"]["CalibratedValue"];

/** What a calibration found of a qubit, by the names that the chip has for it. The type in the schema cannot be written. */
export type Qubit = Record<
  string,
  Measurement | string | number | null | undefined
>;

/** What the last calibration of a chip found. */
export interface Calibration {
  last_calibrated: string;
  qubits: Qubit[];
}

/** All chips, by name. The cloud tells of a change to any key here that begins with "devices". */
export const devicesQuery = queryOptions({
  queryKey: ["devices"],
  queryFn: () =>
    getWholeList(async (part) => {
      const { data } = await client.GET("/devices", {
        params: { query: part },
      });
      // openapi-fetch loses the pairs of numbers in a chip to number[]
      return data!.data as Device[];
    }),
});

/** The chips that one can ask to calibrate, as their laboratories allow it. */
export const calibrationChipsQuery = queryOptions({
  ...devicesQuery,
  select: (chips) =>
    chips.filter(({ is_calibration_allowed }) => is_calibration_allowed),
});

export function getDeviceQuery(name: string) {
  return queryOptions({
    queryKey: ["devices", name],
    queryFn: async () => {
      const { data } = await client.GET("/devices/{name}", {
        params: { path: { name } },
      });
      return data! as Device;
    },
  });
}

/** What the last calibration of a chip found, or null if it was never calibrated. */
export function getCalibrationQuery(name: string) {
  return queryOptions({
    queryKey: ["devices", name, "calibration"],
    queryFn: async (): Promise<Calibration | null> => {
      try {
        const { data } = await client.GET("/calibrations/{name}", {
          params: { path: { name } },
        });
        return data!;
      } catch (error) {
        if (isMissing(error)) return null;
        throw error;
      }
    },
  });
}

/**
 * The frames of the qubits of a chip that a job may play on, as the runner names them: q06_drive for the qubit q6. Those of its
 * couplers are left out, as the cloud does not know which of them have one.
 */
export function getFrames({ qubit_ids, pulse_limits }: Device): string[] {
  const kinds = ["drive", "readout"].filter(
    (kind) => pulse_limits?.max_amplitude[kind],
  );
  const qubits = (qubit_ids ?? []).map(
    (id) => `q${id.replace(/^q/, "").padStart(2, "0")}`,
  );
  return qubits.flatMap((qubit) => kinds.map((kind) => `${qubit}_${kind}`));
}

/** Adds a chip, which is there once a runner has registered with the token. */
export async function addDevice(name: string): Promise<Registration> {
  const { data } = await client.POST("/devices", { body: { name } });
  return data!;
}

/** Lets another computer become the runner of a chip. The one before it goes on until then. */
export async function createRegistration(name: string): Promise<Registration> {
  const { data } = await client.POST("/devices/{name}/token", {
    params: { path: { name } },
  });
  return data!;
}

/** Lets a chip take jobs, or has it take none. */
export async function switchDevice(name: string, is_on: boolean) {
  await client.PUT("/devices/{name}/switch", {
    params: { path: { name } },
    body: { is_on },
  });
}

/** Deletes a chip, whose runner gets in no more. */
export async function deleteDevice(name: string) {
  await client.DELETE("/devices/{name}", { params: { path: { name } } });
}

export function getDeviceStatus(device: Device) {
  if (device.is_switched_off) return "disabled";
  return device.is_online ? "online" : "offline";
}
