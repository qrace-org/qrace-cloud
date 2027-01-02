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

import { Download } from "lucide-react";
import { IconButton } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { getArchiveAddress, getBundleAddress } from "@/lib/api/files";
import { saveAddress } from "@/lib/download";

/** Downloads all files of a project, as they are or with their history. */
export function DownloadButton({ projectId, isDisabled }: Props) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <IconButton
          variant="ghost"
          className="h-7 w-7"
          Icon={Download}
          aria-label="Download all"
          disabled={isDisabled}
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <DropdownMenuItem
          onSelect={() =>
            saveAddress(getArchiveAddress(projectId), "files.zip")
          }
        >
          Files (.zip)
        </DropdownMenuItem>
        <DropdownMenuItem
          onSelect={() =>
            saveAddress(getBundleAddress(projectId), "files.bundle")
          }
        >
          Git repository (.bundle)
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

interface Props {
  projectId: string;
  isDisabled: boolean;
}
