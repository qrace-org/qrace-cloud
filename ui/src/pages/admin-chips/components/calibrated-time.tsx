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
import { RelativeTime } from "@/components/ui/relative-time";
import { getCalibrationQuery } from "@/lib/api/devices";

/** Says when a chip was calibrated, which the list of chips does not have. */
export function CalibratedTime({ device }: Props) {
  const { data: calibration } = useQuery(getCalibrationQuery(device));
  if (!calibration) return "–";
  return <RelativeTime time={calibration.last_calibrated} />;
}

interface Props {
  /** The name of the chip. */
  device: string;
}
