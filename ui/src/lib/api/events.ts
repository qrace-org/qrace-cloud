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

import type { QueryClient, QueryFilters } from "@tanstack/react-query";
import { meQuery } from "./auth";
import { getBookingsKey } from "./bookings";
import { devicesQuery, getDeviceQuery } from "./devices";
import type { components } from "./schema";

type Change = components["schemas"]["Change"];

/** What happens in a file that is open: its content or somebody's cursor in it has changed, or anything may have. */
export type FileEvent = Extract<
  Change,
  { kind: "file" | "cursor" | "everything" }
>;

const fileListeners = new Set<(event: FileEvent) => void>();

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
    notifyFileListeners(change);
    for (const queries of findChanged(change)) {
      queryClient.invalidateQueries(queries);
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

/**
 * Listens to what happens in the files of one's projects, while `watchChanges` does.
 *
 * @returns what stops it
 */
export function watchFiles(listener: (event: FileEvent) => void): () => void {
  fileListeners.add(listener);
  return () => void fileListeners.delete(listener);
}

function notifyFileListeners(change: Change) {
  if (
    change.kind === "file" ||
    change.kind === "cursor" ||
    change.kind === "everything"
  ) {
    fileListeners.forEach((tell) => tell(change));
  }
}

/** Finds what to ask for again after a change. What a newer cloud tells of, and these pages do not know, is nothing to them. */
function findChanged(change: Change): QueryFilters[] {
  switch (change.kind) {
    case "job":
      return [
        { queryKey: ["jobs"] },
        // it takes time from its project
        { queryKey: ["projects"] },
        // the cloud looks at the queues only now and then, and misses a job that ran in between
        { queryKey: devicesQuery.queryKey, exact: true },
      ];
    case "notice":
      // of a project that one joins or leaves, whose tokens go too, of a request that is decided, or of what one may do
      return [
        { queryKey: meQuery.queryKey },
        { queryKey: ["notices"] },
        { queryKey: ["projects"] },
        { queryKey: ["requests"] },
        { queryKey: ["tokens"] },
      ];
    case "device":
      return [{ queryKey: ["devices"] }];
    case "queue":
      // how many jobs wait, and not what the chip keeps itself
      return [
        { queryKey: devicesQuery.queryKey, exact: true },
        { queryKey: getDeviceQuery(change.device).queryKey, exact: true },
      ];
    case "booking":
      return [{ queryKey: getBookingsKey(change.device) }];
    case "project":
      return [{ queryKey: ["projects"] }, { queryKey: ["encryption"] }];
    case "file":
      // an editor that has the file open takes a change of its content by itself
      return [
        { queryKey: ["file-content", change.id] },
        ...(change.revision == null
          ? [{ queryKey: ["files", change.project_id] }]
          : []),
      ];
    case "everything":
      return [{}];
    default:
      return [];
  }
}
