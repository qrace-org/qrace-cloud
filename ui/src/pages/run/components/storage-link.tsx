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
import { Link } from "react-router-dom";
import { makeRequestAddress } from "@/lib/wishes";

/** Leads to where one asks for more storage for a project. */
export function StorageLink({ projectId }: Props) {
  return (
    <Link
      to={makeRequestAddress("storage", projectId)}
      aria-label="Request storage"
      className="underline underline-offset-4 hover:text-foreground"
    >
      Request
    </Link>
  );
}

interface Props {
  projectId: string;
}
