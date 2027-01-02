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

import { Separator } from "react-resizable-panels";

/** The line between two parts, by which they are made wider, also with the arrow keys. */
export function ResizeHandle({ label }: { label: string }) {
  return (
    <Separator
      aria-label={label}
      className="bg-border outline-none transition-colors hover:bg-ring focus-visible:bg-ring aria-[orientation=horizontal]:h-px aria-[orientation=vertical]:w-px"
    />
  );
}
