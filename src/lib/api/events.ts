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
import { getBookingsKey } from "./bookings";
import type { components } from "./schema";

type Change =
  | components["schemas"]["Change"]
  // of a cloud that is newer than the types
  | { kind: "booking"; device: string }
  | { kind: "project"; id: string };

const ADDRESS = "/api/v1/events";
const RETRY_MILLISECONDS = 30_000;

/**
 * Listens to what changes in the cloud, and asks again for what an open page shows of it. A tab that is hidden does not
 * listen: a browser has six connections to a cloud for all its tabs together, unless the cloud is behind HTTP/2.
 *
 * @param queryClient - which keeps what the pages show
 * @returns what stops it
 */
export function watchChanges(queryClient: QueryClient): () => void {
  let events: EventSource | undefined;
  let retry: ReturnType<typeof setTimeout>;
  // whether something may have changed that nobody told
  let isBehind = false;

  function refresh(change: Change) {
    for (const queryKey of findChanged(change)) {
      queryClient.invalidateQueries({ queryKey });
    }
  }

  function connect() {
    events = new EventSource(ADDRESS);
    events.onopen = () => {
      if (isBehind) refresh({ kind: "everything" });
      isBehind = false;
    };
    events.onmessage = ({ data }) => refresh(JSON.parse(data));
    events.onerror = () => {
      isBehind = true;
      // the browser connects again when a stream ends, but not when it is refused
      if (events?.readyState !== EventSource.CLOSED) return;
      queryClient.invalidateQueries(meQuery);
      // not all at once, when a cloud is back
      retry = setTimeout(connect, Math.random() * RETRY_MILLISECONDS);
    };
  }

  function disconnect() {
    clearTimeout(retry);
    events?.close();
  }

  function updateConnection() {
    disconnect();
    if (document.hidden) isBehind = true;
    else connect();
  }

  updateConnection();
  document.addEventListener("visibilitychange", updateConnection);
  return () => {
    document.removeEventListener("visibilitychange", updateConnection);
    disconnect();
  };
}

/** Finds what to ask for again after a change. What a newer cloud tells of, and these pages do not know, is nothing to them. */
function findChanged(change: Change): QueryKey[] {
  switch (change.kind) {
    case "job":
      // it takes time from its project
      return [["jobs"], ["projects"]];
    case "notice":
      // of a project that one joins or leaves, whose tokens go too, or of a request that is decided
      return [["notices"], ["projects"], ["requests"], ["tokens"]];
    case "device":
      return [["devices"]];
    case "booking":
      return [getBookingsKey(change.device)];
    case "project":
      return [["projects"]];
    case "everything":
      // every key begins with nothing
      return [[]];
    default:
      return [];
  }
}
