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

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { updatePassphrase, passphraseQuery } from "@/lib/api/passphrase";
import { PassphraseForm, type PassphraseInput } from "./passphrase-form";

/** The button to change one's passphrase, and the dialog that it opens. */
export function ChangePassphraseDialog() {
  const queryClient = useQueryClient();
  const [isOpen, setIsOpen] = useState(false);
  const { mutate, isPending, error, reset } = useMutation({
    mutationFn: ({ proof, passphrase }: PassphraseInput) =>
      updatePassphrase(proof, passphrase),
    onSuccess: () => {
      queryClient.invalidateQueries(passphraseQuery);
      setIsOpen(false);
    },
    // what one has typed is not to stay in memory
    gcTime: 0,
    // without a network it fails, and does not wait for one
    networkMode: "always",
  });

  function handleOpenChange(shouldOpen: boolean) {
    // one would not hear whether it was changed
    if (isPending) return;
    reset();
    setIsOpen(shouldOpen);
  }

  return (
    <Dialog open={isOpen} onOpenChange={handleOpenChange}>
      <DialogTrigger asChild>
        <Button variant="outline" aria-label="Change passphrase">
          Change
        </Button>
      </DialogTrigger>
      <DialogContent aria-describedby={undefined}>
        <DialogHeader>
          <DialogTitle>Change passphrase</DialogTitle>
        </DialogHeader>
        <PassphraseForm
          proof="Current passphrase"
          isNewAsked
          submitText="Change"
          onSubmit={mutate}
          isPending={isPending}
          error={error}
        />
      </DialogContent>
    </Dialog>
  );
}
