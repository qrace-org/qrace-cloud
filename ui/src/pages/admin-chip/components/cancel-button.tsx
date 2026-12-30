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
import { CircleStop } from "lucide-react";
import { IconButton } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import {
  cancelRecalibration,
  type Recalibration,
} from "@/lib/api/calibrations";
import { getDeviceQuery } from "@/lib/api/devices";

/** The button to stop a calibration that is under way or waits, which asks first. */
export function CancelButton({ recalibration }: Props) {
  const queryClient = useQueryClient();
  const { id, name, device, is_cancel_requested } = recalibration;

  async function handleCancel() {
    await cancelRecalibration(device, id);
    await queryClient.invalidateQueries(getDeviceQuery(device));
  }

  return (
    <ConfirmDialog
      trigger={
        <IconButton
          variant="ghost"
          className="h-8 w-8 text-destructive"
          Icon={CircleStop}
          tooltip="Cancel"
          aria-label={`Cancel ${name}`}
          disabled={is_cancel_requested}
        />
      }
      title={`Cancel calibration “${name}”?`}
      description="The chip keeps the parameters that it had before."
      confirmText="Cancel calibration"
      cancelText="Keep"
      isDestructive
      onConfirm={handleCancel}
    />
  );
}

interface Props {
  /** With the name that people know it by, and its chip. */
  recalibration: Recalibration & { name: string; device: string };
}
