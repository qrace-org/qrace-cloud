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
import { client, CloudError } from "./client";
import type { components } from "./schema";

// the most that the cloud gives at once
const LIMIT = 200;
const DAY_MILLISECONDS = 24 * 60 * 60 * 1000;

export type Device = components["schemas"]["Device"] & {
  /** The chip's names for its qubits, in the order in which circuits count them. The API passes them on untyped. */
  qubit_ids?: string[];
};
export type Booking = components["schemas"]["Booking"];

/** Something that a calibration measured. */
export interface Measurement {
  value: number | string;
  unit: string;
  /** When it was measured, in ISO 8601, if the chip says so. */
  date?: string | null;
}

/** What a calibration found of a qubit, by the names that the chip has for it. */
export type Qubit = Record<string, Measurement | string | number | null>;

/** What the last calibration of a chip found. The API says of its qubits only that they are objects. */
export interface Calibration {
  last_calibrated: string;
  qubits: Qubit[];
}

/** All chips, by name. The cloud tells of a change to any key here that begins with "devices". */
export const devicesQuery = queryOptions({
  queryKey: ["devices"],
  queryFn: async () => {
    const { data } = await client.GET("/devices", {
      params: { query: { limit: LIMIT } },
    });
    // openapi-fetch loses the pairs of numbers in a chip to number[]
    return data!.data as Device[];
  },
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
        if (error instanceof CloudError && error.status === 404) return null;
        throw error;
      }
    },
  });
}

/** The bookings of a chip that are not over, by when they start. The chip has to be online to tell. */
export function getNextBookingsQuery(name: string) {
  return queryOptions({
    queryKey: ["devices", name, "bookings"],
    queryFn: async () => {
      const now = Date.now();
      // the cloud picks them by when they start, and one that has started may still last
      const since = new Date(now - DAY_MILLISECONDS).toISOString();
      const { data } = await client.GET("/devices/{name}/bookings", {
        params: { path: { name }, query: { since, limit: LIMIT } },
      });
      return data!.data.filter(({ ends_at }) => Date.parse(ends_at) > now);
    },
  });
}

export function getDeviceStatus(device: Device) {
  if (device.is_switched_off) return "switched off";
  return device.is_online ? "online" : "offline";
}
