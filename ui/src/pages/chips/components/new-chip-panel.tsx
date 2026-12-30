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

import { useMutation, useSuspenseQuery } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { RegistrationView } from "@/components/ui/registration-view";
import {
  Sheet,
  SheetContent,
  SheetTitle,
  SheetTrigger,
} from "@/components/ui/sheet";
import { addDevice, devicesQuery } from "@/lib/api/devices";
import { NewChipForm } from "./new-chip-form";

/** The button to add a chip, and the panel that it opens. The chip is in the list once its runner is registered. */
export function NewChipPanel() {
  const [isOpen, setIsOpen] = useState(false);
  const { data: devices } = useSuspenseQuery(devicesQuery);
  const creation = useMutation({
    mutationFn: addDevice,
    // the token is not to stay in memory
    gcTime: 0,
  });
  const registration = creation.data;

  return (
    <Sheet open={isOpen} onOpenChange={setIsOpen}>
      <SheetTrigger asChild>
        <Button>
          <Plus className="mr-2 h-4 w-4" />
          New chip
        </Button>
      </SheetTrigger>
      <SheetContent
        aria-describedby={undefined}
        className="overflow-y-auto sm:max-w-lg"
        // a click beside the panel is too easily made
        onInteractOutside={(event) => event.preventDefault()}
        onCloseAutoFocus={creation.reset}
      >
        <div className="grid gap-6">
          <SheetTitle>New chip</SheetTitle>
          {registration ? (
            <RegistrationView
              registration={registration}
              isRegistered={devices.some(
                ({ name }) => name === registration.device,
              )}
              onDone={() => setIsOpen(false)}
            />
          ) : (
            <NewChipForm
              onSubmit={creation.mutate}
              isPending={creation.isPending}
              error={creation.error}
            />
          )}
        </div>
      </SheetContent>
    </Sheet>
  );
}
