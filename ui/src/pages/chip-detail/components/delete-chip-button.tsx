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
import { Trash2 } from "lucide-react";
import { useNavigate } from "react-router-dom";
import { ChipQuestion } from "@/components/chip-name";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { deleteDevice, devicesQuery } from "@/lib/api/devices";

/** The button to delete a chip, which asks first and leads back to the others. */
export function DeleteChipButton({ name }: Props) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();

  async function handleDelete() {
    await deleteDevice(name);
    navigate("/chips", { replace: true });
    await queryClient.invalidateQueries({ ...devicesQuery, exact: true });
  }

  return (
    <ConfirmDialog
      trigger={
        <Button variant="destructive-outline">
          <Trash2 className="mr-2 h-4 w-4" />
          Delete
        </Button>
      }
      title={<ChipQuestion name={name} text={`Delete chip “${name}”?`} />}
      description="Its runner loses access, and its jobs that have not ended fail."
      confirmText="Delete"
      isDestructive
      onConfirm={handleDelete}
    />
  );
}

interface Props {
  name: string;
}
