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
import {
  useMutation,
  useQuery,
  useQueryClient,
  useSuspenseQuery,
} from "@tanstack/react-query";
import { DateTime, Interval } from "luxon";
import { useForm } from "react-hook-form";
import { ProjectName } from "@/components/project-name";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { InfoTooltip } from "@/components/ui/info-tooltip";
import { Input } from "@/components/ui/input";
import { NumberInput } from "@/components/ui/number-input";
import { SelectInput } from "@/components/ui/select-input";
import { SheetTitle } from "@/components/ui/sheet";
import { Textarea } from "@/components/ui/textarea";
import { meQuery } from "@/lib/api/auth";
import {
  type Booking,
  type BookingRules,
  createBooking,
  getBookingsKey,
  getBookingsQuery,
} from "@/lib/api/bookings";
import { projectsQuery } from "@/lib/api/projects";
import { formatInputTime } from "@/lib/time";
import { z } from "@/lib/zod";
import {
  findProblem,
  formatLength,
  formatMaxPerDay,
} from "./booking-problem";
import { USES } from "./task-types";

const QUARTER_MINUTES = 15;
const DEFAULT_MINUTES = 60;
// what the list has for a booking that is for no project
const ONESELF = "me";
const MAX_REASON = 2000;
const ALL_USES = Object.entries(USES).map(([value, { text }]) => ({
  value,
  text,
}));

/** Asks for whom and what to book a chip, when and for how long, and says what the chip would refuse before it is sent. */
export function NewBookingForm({
  deviceName,
  rules,
  start,
  minutes = DEFAULT_MINUTES,
  onCreated,
}: Props) {
  const queryClient = useQueryClient();
  const { data: me } = useSuspenseQuery(meQuery);
  const { data: projects } = useSuspenseQuery(projectsQuery);
  const shared = projects.filter(
    ({ is_personal, is_active, qpu_seconds }) =>
      !is_personal && is_active && qpu_seconds > 0,
  );
  const isCalibrator =
    rules.is_calibration_allowed && me.may_calibrate.includes(deviceName);
  const today = DateTime.utc().startOf("day");
  // from the start of the day, as one that is over still counts for its day
  const othersQuery = getBookingsQuery(
    deviceName,
    Interval.after(today, { days: rules.max_days_ahead + 1 }) as Interval<true>,
  );
  const { data: others = [] } = useQuery(othersQuery);
  const schema = z
    .object({
      holder: z.string(),
      use: z.string(),
      start: z.string(),
      minutes: z.coerce.number<number>("Required"),
      reason: z.string().trim(),
    })
    .superRefine(({ use, start, minutes, reason }, context) => {
      if (use !== "jobs" && !reason) {
        context.addIssue({
          code: "custom",
          path: ["reason"],
          message: "Required",
        });
      }
      const problem = findProblem(start, minutes, rules, others, me.id);
      if (!problem) return;
      const { field, message } = problem;
      context.addIssue({ code: "custom", path: [field], message });
    });
  const form = useForm({
    resolver: zodResolver(schema),
    defaultValues: {
      holder: ONESELF,
      use: "jobs",
      start: formatInputTime(start ?? getNextQuarter()),
      minutes: Math.min(
        Math.max(minutes, Math.ceil(rules.min_length / 60)),
        Math.floor(rules.max_length / 60),
      ),
      reason: "",
    },
  });
  const isForCalibration = form.watch("use") !== "jobs";
  const { mutate, isPending, error } = useMutation({
    mutationFn: async (values: z.output<typeof schema>) => {
      const { holder, use, start, minutes, reason } = values;
      const time = Interval.after(DateTime.fromISO(start), {
        minutes,
      }) as Interval<true>;
      try {
        const projectId = holder === ONESELF ? undefined : holder;
        return await createBooking(deviceName, {
          time,
          projectId,
          taskTypes: USES[use].taskTypes,
          ...(isForCalibration && { reason }),
        });
      } catch (error) {
        // the chip has its own words for it, with times in UTC
        const others = await queryClient.fetchQuery(othersQuery);
        const problem = findProblem(start, minutes, rules, others, me.id);
        throw problem ? new Error(problem.message) : error;
      }
    },
    onSuccess: onCreated,
    // somebody else may have been faster, so also if it fails
    onSettled: () =>
      queryClient.invalidateQueries({ queryKey: getBookingsKey(deviceName) }),
  });

  return (
    <Form {...form}>
      <form
        onSubmit={form.handleSubmit((values) => mutate(values))}
        className="grid gap-6"
      >
        <div className="flex items-center gap-2">
          <SheetTitle>New booking</SheetTitle>
          <InfoTooltip label="the rules" side="right">
            <ul className="grid gap-1">
              <li>
                {formatLength(rules.min_length)} to{" "}
                {formatLength(rules.max_length)}
              </li>
              <li>{formatMaxPerDay(rules.max_per_day)}</li>
              <li>Max {rules.max_days_ahead} days ahead</li>
              <li>
                Open to others after {formatLength(rules.max_idle_time)} idle
              </li>
            </ul>
          </InfoTooltip>
        </div>
        {shared.length > 0 && (
          <FormRow control={form.control} name="holder" label="For">
            {(field) => (
              <SelectInput
                {...field}
                options={[
                  { value: ONESELF, text: "You" },
                  ...shared.map((project) => ({
                    value: project.id,
                    text: <ProjectName project={project} />,
                  })),
                ]}
              />
            )}
          </FormRow>
        )}
        {isCalibrator && (
          <FormRow
            control={form.control}
            name="use"
            label="Type"
            info="One for calibration needs an approval"
          >
            {(field) => <SelectInput {...field} options={ALL_USES} />}
          </FormRow>
        )}
        <FormRow control={form.control} name="start" label="Start">
          {(field) => <Input {...field} type="datetime-local" />}
        </FormRow>
        <FormRow control={form.control} name="minutes" label="Duration">
          {(field) => (
            <NumberInput
              {...field}
              unit="min"
              aria-label="Duration in minutes"
              min={0}
            />
          )}
        </FormRow>
        {isForCalibration && (
          <FormRow control={form.control} name="reason" label="Reason">
            {(field) => <Textarea {...field} maxLength={MAX_REASON} />}
          </FormRow>
        )}
        <ErrorText error={error} />
        <Button type="submit" disabled={isPending}>
          Book
        </Button>
      </form>
    </Form>
  );
}

interface Props {
  deviceName: string;
  rules: BookingRules;
  /** When it is to start, unless as soon as it can. */
  start?: DateTime;
  minutes?: number;
  onCreated: (booking: Booking) => void;
}

/** Finds the next time that a clock shows a full quarter of an hour. */
function getNextQuarter(): DateTime {
  const hour = DateTime.now().startOf("hour");
  const passed = DateTime.now().diff(hour).as("minutes");
  const quarters = Math.floor(passed / QUARTER_MINUTES) + 1;
  return hour.plus({ minutes: quarters * QUARTER_MINUTES });
}
