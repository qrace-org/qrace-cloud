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
import { useForm } from "react-hook-form";
import { RequestDetails } from "@/components/request-details";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { SheetClose } from "@/components/ui/sheet";
import { Textarea } from "@/components/ui/textarea";
import {
  decideRequest,
  getRequestQuery,
  type Request,
  requestsQuery,
  type WishKind,
} from "@/lib/api/requests";
import { projectsQuery } from "@/lib/api/projects";

const MAX_ANSWER = 2000;
/** What happens if one grants a request. */
const EFFECTS: Record<WishKind, string> = {
  time: "If you grant it, the project gets the time at once.",
  "new-project": "If you grant it, they get the project and its time at once.",
  membership:
    "If you grant it, they are in the project at once, and their jobs use its time.",
  pulses:
    "If you grant it, jobs of the project may have their own pulses at once.",
};

/** Why there is nothing more to decide, if it was not oneself who decided. */
const OVERTAKEN: Partial<Record<Request["status"], string>> = {
  granted: "Somebody else has granted it.",
  declined: "Somebody else has declined it.",
  withdrawn: "The one who asked has taken it back.",
};

/** Shows a request in the panel at the side, takes the answer if it waits for one, and leads to the next. */
export function Decision({ request, next, onNext }: Props) {
  const queryClient = useQueryClient();
  const { data: current = request } = useQuery(getRequestQuery(request.id));
  const form = useForm({ defaultValues: { answer: "" } });
  const { mutate, data, isPending, error } = useMutation({
    mutationFn: (is_granted: boolean) =>
      decideRequest(request.id, { is_granted, ...form.getValues() }),
    onSuccess: (decided) =>
      queryClient.setQueryData(getRequestQuery(request.id).queryKey, decided),
    // someone else may have decided meanwhile, so also if it fails
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries(requestsQuery),
        queryClient.invalidateQueries(projectsQuery),
      ]),
  });

  if (request.status === "pending" && current.status !== "pending") {
    return (
      <div className="grid gap-6">
        <RequestDetails request={current} isAskerShown />
        <p role="status" className="text-sm">
          {data ? `${data.email} gets your answer.` : OVERTAKEN[current.status]}
        </p>
        {next ? (
          <Button autoFocus onClick={() => onNext(next)}>
            Next request
          </Button>
        ) : (
          <SheetClose asChild>
            <Button autoFocus variant="outline">
              Close
            </Button>
          </SheetClose>
        )}
      </div>
    );
  }
  return (
    <div className="grid gap-6">
      <RequestDetails request={current} isAskerShown />
      {current.status === "pending" && (
        <Form {...form}>
          <FormRow
            control={form.control}
            name="answer"
            label="Your answer"
            hint="They read it with your decision. You may leave it empty."
          >
            {(field) => <Textarea {...field} maxLength={MAX_ANSWER} />}
          </FormRow>
          <p className="text-sm text-muted-foreground">
            {EFFECTS[request.wish.kind]} A decision cannot be changed.
          </p>
          <ErrorText error={error} />
          <div className="grid grid-cols-2 gap-3">
            <Button
              variant="outline"
              disabled={isPending}
              onClick={() => mutate(false)}
            >
              Decline
            </Button>
            <Button disabled={isPending} onClick={() => mutate(true)}>
              Grant
            </Button>
          </div>
        </Form>
      )}
    </div>
  );
}

interface Props {
  request: Request;
  /** Another that waits, if there is one. */
  next?: Request;
  onNext: (request: Request) => void;
}
