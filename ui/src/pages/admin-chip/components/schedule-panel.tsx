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

import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { DateTime } from "luxon";
import { Pencil } from "lucide-react";
import { useState } from "react";
import { useForm } from "react-hook-form";
import { Button, IconButton } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { Input } from "@/components/ui/input";
import { NumberInput } from "@/components/ui/number-input";
import {
  Sheet,
  SheetContent,
  SheetTitle,
  SheetTrigger,
} from "@/components/ui/sheet";
import { Switch } from "@/components/ui/switch";
import { deleteSchedule, setSchedule } from "@/lib/api/calibrations";
import { type Device, getDeviceQuery } from "@/lib/api/devices";
import { formatInputTime } from "@/lib/time";
import { z } from "@/lib/zod";

const DEFAULT_HOURS = 24;
const HOUR_SECONDS = 3600;
const SCHEMA = z.object({
  isEnabled: z.boolean(),
  start: z.string().min(1, "Required"),
  hours: z.coerce.number<number>("Required").positive("Must be more than 0"),
});

/** The button to change when a chip is calibrated as a whole, and the panel that it opens. */
export function SchedulePanel(props: Props) {
  const [isOpen, setIsOpen] = useState(false);

  return (
    <Sheet open={isOpen} onOpenChange={setIsOpen}>
      <SheetTrigger asChild>
        <IconButton
          variant="ghost"
          className="h-8 w-8"
          Icon={Pencil}
          tooltip="Edit"
          aria-label="Edit schedule"
          disabled={!props.device.is_online}
        />
      </SheetTrigger>
      <SheetContent
        aria-describedby={undefined}
        className="overflow-y-auto sm:max-w-md"
      >
        <SheetTitle className="mb-6">Calibration schedule</SheetTitle>
        <ScheduleForm {...props} onSaved={() => setIsOpen(false)} />
      </SheetContent>
    </Sheet>
  );
}

interface Props {
  device: Device;
  /** In seconds. Nothing if it does not come by itself. */
  interval?: number | null;
  next?: string | null;
}

function ScheduleForm({ device, interval, next, onSaved }: ScheduleFormProps) {
  const queryClient = useQueryClient();
  const form = useForm({
    resolver: zodResolver(SCHEMA),
    defaultValues: {
      isEnabled: !!interval,
      start: formatInputTime(next ? DateTime.fromISO(next) : DateTime.now()),
      hours: interval ? interval / HOUR_SECONDS : DEFAULT_HOURS,
    },
  });
  const { mutate, isPending, error } = useMutation({
    mutationFn: ({ isEnabled, start, hours }: z.output<typeof SCHEMA>) =>
      isEnabled
        ? setSchedule(device.name, {
            starts_at: DateTime.fromISO(start).toISO(),
            interval: hours * HOUR_SECONDS,
          })
        : deleteSchedule(device.name),
    onSuccess: async () => {
      await queryClient.invalidateQueries(getDeviceQuery(device.name));
      onSaved();
    },
  });
  const isEnabled = form.watch("isEnabled");

  return (
    <Form {...form}>
      <form
        onSubmit={form.handleSubmit((values) => mutate(values))}
        className="grid gap-6"
      >
        <FormRow
          control={form.control}
          name="isEnabled"
          label="Enabled"
          info="A restart of the runner enables it again"
        >
          {({ value, onChange, ...field }) => (
            <Switch {...field} checked={value} onCheckedChange={onChange} />
          )}
        </FormRow>
        {isEnabled && (
          <>
            <FormRow control={form.control} name="start" label="Start">
              {(field) => <Input {...field} type="datetime-local" />}
            </FormRow>
            <FormRow control={form.control} name="hours" label="Interval">
              {(field) => (
                <NumberInput
                  {...field}
                  unit="h"
                  aria-label="Interval in hours"
                  min={0}
                />
              )}
            </FormRow>
          </>
        )}
        <ErrorText error={error} />
        <Button type="submit" disabled={isPending}>
          Save
        </Button>
      </form>
    </Form>
  );
}

interface ScheduleFormProps extends Props {
  onSaved: () => void;
}
