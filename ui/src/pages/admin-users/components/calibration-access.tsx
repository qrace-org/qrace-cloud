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

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Question } from "@/components/ui/confirm-dialog";
import { ChipQuestion } from "@/components/chip-name";
import { DetailItem } from "@/components/ui/detail-item";
import { ErrorText } from "@/components/ui/error-text";
import { Switch } from "@/components/ui/switch";
import { TwinBadge } from "@/components/ui/twin-badge";
import { devicesQuery } from "@/lib/api/devices";
import { type User, updateCalibrationAccess } from "@/lib/api/users";

/** Shows which chips a user may calibrate, and lets them or takes it back, after a question. Without a chip that allows
 * it, nothing. */
export function CalibrationAccess({ user }: Props) {
  const queryClient = useQueryClient();
  const { data = [] } = useQuery(devicesQuery);
  // leave that somebody has can be taken back anywhere
  const chips = data.filter(
    ({ name, is_calibration_allowed }) =>
      is_calibration_allowed || user.may_calibrate.includes(name),
  );
  const [asked, setAsked] = useState("");
  const [isAsking, setIsAsking] = useState(false);
  const granting = useMutation({
    mutationFn: (chip: string) => update(chip, true),
  });

  async function update(chip: string, isAllowed: boolean) {
    await updateCalibrationAccess(user.id, chip, isAllowed);
    // it may be one's own, and what waits for an approval goes with it
    await queryClient.invalidateQueries();
  }

  function handleChange(chip: string, isAllowed: boolean) {
    if (isAllowed) return granting.mutate(chip);
    setAsked(chip);
    setIsAsking(true);
  }

  if (chips.length === 0) return null;
  return (
    <section className="grid gap-3 text-sm">
      <h3 className="font-medium">Calibration access</h3>
      <dl className="grid gap-3">
        {chips.map(({ name, twin_of }) => (
          <DetailItem key={name} label={name}>
            <span className="flex items-center gap-3">
              {twin_of && <TwinBadge />}
              <Switch
                aria-label={`Calibration access to ${name}`}
                checked={user.may_calibrate.includes(name)}
                disabled={granting.isPending}
                onCheckedChange={(isOn) => handleChange(name, isOn)}
              />
            </span>
          </DetailItem>
        ))}
      </dl>
      <ErrorText error={granting.error} />
      <Question
        isOpen={isAsking}
        onOpenChange={setIsAsking}
        title={
          <ChipQuestion
            name={asked}
            text={`Remove calibration access to “${asked}”?`}
          />
        }
        description="Their bookings for calibration are cancelled, also one that has begun."
        confirmText="Remove"
        isDestructive
        onConfirm={() => update(asked, false)}
      />
    </section>
  );
}

interface Props {
  user: User;
}
