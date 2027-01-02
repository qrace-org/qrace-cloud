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

import { Upload } from "lucide-react";
import { type ChangeEvent, useRef } from "react";
import { IconButton } from "@/components/ui/button";
import { BUNDLE_ENDING, FILE_ENDING } from "@/lib/api/files";

/** Lets one choose files of one's computer. */
export function UploadButton({ onUpload, isUploading }: Props) {
  const inputRef = useRef<HTMLInputElement>(null);

  function handleChange({ target }: ChangeEvent<HTMLInputElement>) {
    onUpload([...(target.files ?? [])]);
    // or the same file could not be chosen again, once it is right
    target.value = "";
  }

  return (
    <>
      <input
        ref={inputRef}
        type="file"
        multiple
        accept={`${FILE_ENDING},${BUNDLE_ENDING}`}
        aria-label="Files to upload"
        className="hidden"
        onChange={handleChange}
      />
      <IconButton
        variant="ghost"
        className="h-7 w-7"
        Icon={Upload}
        aria-label="Upload"
        disabled={isUploading}
        onClick={() => inputRef.current?.click()}
      />
    </>
  );
}

interface Props {
  onUpload: (files: File[]) => void;
  isUploading: boolean;
}
