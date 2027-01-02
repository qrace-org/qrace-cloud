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

import { useQueryClient } from "@tanstack/react-query";
import { ChipQuestion } from "@/components/chip-name";
import { EnableButton } from "@/components/ui/enable-button";
import { type Device, devicesQuery, switchDevice } from "@/lib/api/devices";

/** The button to have a chip take no jobs, or to let it take them again. */
export function SwitchButton({ device }: Props) {
  const queryClient = useQueryClient();

  async function handleChange(isEnabled: boolean) {
    await switchDevice(device.name, isEnabled);
    await queryClient.invalidateQueries(devicesQuery);
  }

  return (
    <EnableButton
      isEnabled={!device.is_switched_off}
      title={
        <ChipQuestion
          name={device.name}
          twinOf={device.twin_of ?? null}
          text={`Disable chip “${device.name}”?`}
        />
      }
      description={describeDisabling(device.waiting_jobs)}
      onChange={handleChange}
    />
  );
}

interface Props {
  device: Device;
}

function describeDisabling(waitingJobs: number): string {
  if (waitingJobs === 0) return "It takes no jobs until it is enabled again.";
  const queue = waitingJobs === 1 ? "the job" : `the ${waitingJobs} jobs`;
  const verb = waitingJobs === 1 ? "waits" : "wait";
  return `It takes no new jobs, and ${queue} in its queue ${verb} until it is enabled again.`;
}
