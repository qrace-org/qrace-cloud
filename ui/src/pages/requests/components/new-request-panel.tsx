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


import { useQuery } from "@tanstack/react-query";
import { useSearchParams } from "react-router-dom";
import { Sheet, SheetContent, SheetTitle } from "@/components/ui/sheet";
import { calibrationChipsQuery } from "@/lib/api/devices";
import { FORM_WISHES, type FormWishKind } from "@/lib/wishes";
import { NewRequestForm } from "./new-request-form";

/**
 * Asks for something, in the panel at the side. It is open if the address says what for, as `makeRequestAddress` writes it,
 * so every page can lead here, and people can send each other such a link.
 */
export function NewRequestPanel() {
  const [query, setQuery] = useSearchParams();
  const kind = query.get("new") ?? "";
  const { data: chips = [] } = useQuery(calibrationChipsQuery);
  const isOffered =
    Object.keys(FORM_WISHES).includes(kind) &&
    (kind !== "calibration" || chips.length > 0);
  const close = () => setQuery({}, { replace: true });

  return (
    <Sheet open={isOffered} onOpenChange={close}>
      <SheetContent
        aria-describedby={undefined}
        className="overflow-y-auto sm:max-w-md"
      >
        <SheetTitle className="mb-6">New request</SheetTitle>
        <NewRequestForm
          kind={kind as FormWishKind}
          projectId={query.get("project") ?? undefined}
          onSent={close}
        />
      </SheetContent>
    </Sheet>
  );
}
