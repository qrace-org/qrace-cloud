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


import { QueryCache, QueryClient } from "@tanstack/react-query";
import { CloudError, isMissing, isSignedOut } from "./api/client";

const MAX_RETRIES = 3;

/** Keeps what the cloud answered, for all pages. */
export const queryClient: QueryClient = new QueryClient({
  queryCache: new QueryCache({
    onError: (error, { queryKey, state }) => {
      // the session ended while the page was open, or what it shows was deleted: without what it had, the page fails as one
      // that is opened then
      const isOver = isSignedOut(error) || isMissing(error);
      if (isOver && state.data !== undefined) {
        queryClient.resetQueries({ queryKey, exact: true });
      }
    },
  }),
  defaultOptions: {
    queries: {
      // an answer stays the same, and only its lack may pass
      retry: (count, error) =>
        !(error instanceof CloudError) && count < MAX_RETRIES,
    },
  },
});
