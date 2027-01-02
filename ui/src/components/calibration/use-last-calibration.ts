// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

import { useInfiniteQuery } from "@tanstack/react-query";
import {
  getRecalibrationsQuery,
  type Recalibration,
} from "@/lib/api/calibrations";

/** Finds the calibration of a chip that is under way, or else the last one, if there was one. */
export function useLastCalibration(chip: string): Recalibration | undefined {
  const { data = [] } = useInfiniteQuery(getRecalibrationsQuery(chip));
  return (
    data.find(({ status }) => status === "started") ??
    data.find(({ started_at }) => started_at)
  );
}
