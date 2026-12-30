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

import { useMutation } from "@tanstack/react-query";
import { KeyRound } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { RegistrationView } from "@/components/ui/registration-view";
import {
  Sheet,
  SheetContent,
  SheetTitle,
  SheetTrigger,
} from "@/components/ui/sheet";
import { createRegistration, type Device } from "@/lib/api/devices";

/** The button to move a chip to another computer, and the panel that it opens. */
export function NewTokenPanel({ device }: Props) {
  const [isOpen, setIsOpen] = useState(false);
  const [lastRegistration, setLastRegistration] = useState("");
  const creation = useMutation({
    mutationFn: createRegistration,
    // the token is not to stay in memory
    gcTime: 0,
  });

  function open() {
    setLastRegistration(device.registered_at);
    creation.mutate(device.name);
  }

  return (
    <Sheet open={isOpen} onOpenChange={setIsOpen}>
      <SheetTrigger asChild>
        <Button variant="outline" onClick={open}>
          <KeyRound className="mr-2 h-4 w-4" />
          New token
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
          <SheetTitle>New token</SheetTitle>
          <ErrorText error={creation.error} />
          {creation.data && (
            <RegistrationView
              registration={creation.data}
              isRegistered={device.registered_at !== lastRegistration}
              onDone={() => setIsOpen(false)}
            />
          )}
        </div>
      </SheetContent>
    </Sheet>
  );
}

interface Props {
  device: Device;
}
