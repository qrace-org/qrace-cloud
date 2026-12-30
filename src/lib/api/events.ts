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


import type { QueryClient, QueryKey } from "@tanstack/react-query";
import { meQuery } from "./auth";
import type { components } from "./schema";

type Change = components["schemas"]["Change"];

const ADDRESS = "/api/v1/events";
const RETRY_MILLISECONDS = 30_000;
/** What to ask for again after each kind of change. */
const CHANGED: Record<Change["kind"], QueryKey[]> = {
  // a job takes time from its project
  job: [["jobs"], ["projects"]],
  // the cloud gives notice of a project that one joins or leaves, and of a request that is decided
  notice: [["notices"], ["projects"], ["requests"]],
  device: [["devices"]],
  // every key begins with nothing
  everything: [[]],
};

/**
 * Listens to what changes in the cloud, and asks again for what an open page shows of it.
 *
 * @param queryClient - which keeps what the pages show
 * @returns what stops it
 */
export function watchChanges(queryClient: QueryClient): () => void {
  let events: EventSource;
  let retry: ReturnType<typeof setTimeout>;
  let isFirst = true;

  function refresh(change: Change["kind"]) {
    for (const queryKey of CHANGED[change]) {
      queryClient.invalidateQueries({ queryKey });
    }
  }

  function connect() {
    events = new EventSource(ADDRESS);
    events.onopen = () => {
      // nobody told what changed since the last connection ended
      if (!isFirst) refresh("everything");
      isFirst = false;
    };
    events.onmessage = ({ data }) => refresh(JSON.parse(data).kind);
    events.onerror = () => {
      // the browser connects again when a stream ends, but not when it is refused
      if (events.readyState !== EventSource.CLOSED) return;
      queryClient.invalidateQueries(meQuery);
      retry = setTimeout(connect, RETRY_MILLISECONDS);
    };
  }

  connect();
  return () => {
    clearTimeout(retry);
    events.close();
  };
}
