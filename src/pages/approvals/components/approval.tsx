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
import { useNamedRequests } from "@/hooks/use-named-requests";
import {
  decideRequest,
  getRequestQuery,
  getRequestStatus,
  type Request,
  requestsQuery,
} from "@/lib/api/requests";
import { noticesQuery } from "@/lib/api/notices";
import { projectsQuery } from "@/lib/api/projects";

const MAX_COMMENT = 2000;

/** Shows a request in the panel at the side, where it is approved or rejected, and leads to the next. */
export function Approval({ request, next, onNext }: Props) {
  const queryClient = useQueryClient();
  const { data = request } = useQuery(getRequestQuery(request.id));
  const [current] = useNamedRequests([data]);
  const form = useForm({ defaultValues: { answer: "" } });
  const { mutate, isSuccess, isPending, error } = useMutation({
    mutationFn: (is_granted: boolean) =>
      decideRequest(request.id, { is_granted, ...form.getValues() }),
    onSuccess: (decided) =>
      queryClient.setQueryData(getRequestQuery(request.id).queryKey, decided),
    // someone else may have decided meanwhile, so also if it fails
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries(requestsQuery),
        queryClient.invalidateQueries(projectsQuery),
        // that somebody asked goes with it
        queryClient.invalidateQueries(noticesQuery),
      ]),
  });

  if (request.status === "pending" && current.status !== "pending") {
    return (
      <div className="grid gap-6">
        <RequestDetails request={current} isUserShown />
        <p role="status" className={isSuccess ? "sr-only" : "text-sm"}>
          {!isSuccess && "Already "}
          {getRequestStatus(current)}
        </p>
        {next ? (
          <Button autoFocus onClick={() => onNext(next)}>
            Next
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
      <RequestDetails request={current} isUserShown />
      {current.status === "pending" && (
        <Form {...form}>
          <FormRow
            control={form.control}
            name="answer"
            label="Comment"
          >
            {(field) => (
              <Textarea
                {...field}
                maxLength={MAX_COMMENT}
                placeholder="Optional"
              />
            )}
          </FormRow>
          <ErrorText error={error} />
          <div className="grid grid-cols-2 gap-3">
            <Button
              variant="outline"
              disabled={isPending}
              onClick={() => mutate(false)}
            >
              Reject
            </Button>
            <Button disabled={isPending} onClick={() => mutate(true)}>
              Approve
            </Button>
          </div>
        </Form>
      )}
    </div>
  );
}

interface Props {
  request: Request;
  /** Another that is pending, if there is one. */
  next?: Request;
  onNext: (request: Request) => void;
}
