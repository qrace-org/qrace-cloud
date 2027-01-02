// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.
import { CircleAlert } from "lucide-react";
import { InfoTooltip } from "@/components/ui/info-tooltip";
import { StorageLink } from "./storage-link";

/** Warns that a project has no room for another version of a file, and leads to where one asks for more. */
export function StorageWarning({ projectId }: Props) {
  return (
    <div
      role="status"
      className="flex items-center gap-2 border-b bg-signal/10 px-3 py-2 text-sm"
    >
      <CircleAlert className="h-4 w-4 shrink-0 text-signal" aria-hidden />
      Storage full
      <InfoTooltip label="full storage">
        A changed file still runs, but without a version.
      </InfoTooltip>
      <StorageLink projectId={projectId} />
    </div>
  );
}

interface Props {
  projectId: string;
}
