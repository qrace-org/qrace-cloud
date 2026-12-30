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
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { Input } from "@/components/ui/input";
import { SheetTitle } from "@/components/ui/sheet";
import { meQuery } from "@/lib/api/auth";
import {
  type Booking,
  type BookingRules,
  createBooking,
  getBookingsKey,
  getBookingsQuery,
} from "@/lib/api/bookings";
import { z } from "@/lib/zod";
import {
  findProblem,
  formatLength,
  formatLengths,
  formatTimes,
} from "./booking-problem";

const INPUT_FORMAT = "yyyy-MM-dd'T'HH:mm";
const QUARTER_MINUTES = 15;
const DEFAULT_MINUTES = 60;

/** Asks when to book a chip and for how long, and says what the chip would refuse before it is sent. */
export function NewBookingForm({
  deviceName,
  rules,
  start,
  minutes = DEFAULT_MINUTES,
  onCreated,
}: Props) {
  const queryClient = useQueryClient();
  const { data: me } = useSuspenseQuery(meQuery);
  const today = DateTime.utc().startOf("day");
  // one of yesterday may last until today, and one that is over still counts for its day
  const othersQuery = getBookingsQuery(
    deviceName,
    Interval.fromDateTimes(
      today.minus({ days: 1 }),
      today.plus({ days: rules.max_days_ahead + 1 }),
    ) as Interval<true>,
  );
  const { data: others = [] } = useQuery(othersQuery);
  const schema = z
    .object({
      start: z.string(),
      minutes: z.coerce.number<number>("Give a number of minutes."),
    })
    .superRefine(({ start, minutes }, context) => {
      const startsAt = DateTime.fromISO(start);
      const problem = findProblem(startsAt, minutes, rules, others, me.id);
      if (!problem) return;
      const { field, message } = problem;
      context.addIssue({ code: "custom", path: [field], message });
    });
  const form = useForm({
    resolver: zodResolver(schema),
    defaultValues: {
      start: (start ?? getNextQuarter()).toFormat(INPUT_FORMAT),
      minutes: Math.min(
        Math.max(minutes, Math.ceil(rules.min_length / 60)),
        Math.floor(rules.max_length / 60),
      ),
    },
  });
  const [startText, length] = form.watch(["start", "minutes"]);
  const { mutate, isPending, error } = useMutation({
    mutationFn: async ({ start, minutes }: z.output<typeof schema>) => {
      const startsAt = DateTime.fromISO(start);
      const time = Interval.after(startsAt, { minutes }) as Interval<true>;
      try {
        return await createBooking(deviceName, time);
      } catch (error) {
        // the chip has its own words for it, with times in UTC
        const others = await queryClient.fetchQuery(othersQuery);
        const problem = findProblem(startsAt, minutes, rules, others, me.id);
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
        <SheetTitle>New booking</SheetTitle>
        <FormRow control={form.control} name="start" label="Starts">
          {(field) => <Input {...field} type="datetime-local" />}
        </FormRow>
        <FormRow
          control={form.control}
          name="minutes"
          label="Minutes"
          hint={formatEnd(startText, length)}
        >
          {(field) => <Input {...field} type="number" min={0} step="any" />}
        </FormRow>
        <ul className="grid list-disc gap-1 pl-4 text-sm text-muted-foreground">
          <li>
            {formatLengths(rules)}, and starts within {rules.max_days_ahead}{" "}
            days.
          </li>
          <li>You may book {formatTimes(rules.max_per_day)}.</li>
          <li>
            If you run nothing for {formatLength(rules.max_idle_time)}, the
            jobs of others run meanwhile.
          </li>
        </ul>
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

function formatEnd(start: string, minutes: number): string | undefined {
  const end = DateTime.fromISO(start).plus({ minutes: Number(minutes) });
  if (!end.isValid) return undefined;
  return `Until ${end.toLocaleString(DateTime.DATETIME_MED)}.`;
}
