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


import { useMutation, useQueryClient } from "@tanstack/react-query";
import { RequestDetails } from "@/components/request-details";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import {
  type Request,
  requestsQuery,
  withdrawRequest,
} from "@/lib/api/requests";

/** Shows a request of one's own in the panel at the side, where it can be cancelled. */
export function RequestSummary({ request }: Props) {
  const queryClient = useQueryClient();
  const withdrawal = useMutation({
    mutationFn: () => withdrawRequest(request.id),
    // it may have been decided meanwhile, so also if that fails
    onSettled: () => queryClient.invalidateQueries(requestsQuery),
  });

  return (
    <div className="grid gap-6">
      <RequestDetails request={request} />
      <ErrorText error={withdrawal.error} />
      {request.status === "pending" && (
        <Button
          variant="outline"
          className="w-fit"
          disabled={withdrawal.isPending}
          onClick={() => withdrawal.mutate()}
        >
          Cancel request
        </Button>
      )}
    </div>
  );
}

interface Props {
  request: Request;
}
