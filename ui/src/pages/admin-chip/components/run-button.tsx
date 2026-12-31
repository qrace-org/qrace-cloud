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
import { Play } from "lucide-react";
import { IconButton } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { type Device, getDeviceQuery } from "@/lib/api/devices";

const STARTING =
  "It starts once the queue is empty, and new jobs wait until it has finished.";
const RESTARTING =
  "It starts once the queue is empty, new jobs wait until it has finished, and its schedule restarts from now.";

/** The button to calibrate a chip now, which asks first. */
export function RunButton({ name, device, isScheduled, onRun }: Props) {
  const queryClient = useQueryClient();

  async function handleRun() {
    await onRun();
    await queryClient.invalidateQueries(getDeviceQuery(device.name));
  }

  return (
    <ConfirmDialog
      trigger={
        <IconButton
          variant="ghost"
          className="h-8 w-8"
          Icon={Play}
          tooltip="Run"
          aria-label={`Run ${name}`}
          disabled={!device.is_online}
        />
      }
      title={`Run calibration “${name}”?`}
      description={isScheduled ? RESTARTING : STARTING}
      confirmText="Run"
      onConfirm={handleRun}
    />
  );
}

interface Props {
  /** The name of the calibration. */
  name: string;
  device: Device;
  /** Whether it has a schedule, which then restarts from now. */
  isScheduled?: boolean;
  onRun: () => Promise<void>;
}
