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


import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { useState } from "react";
import { useBlocker } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { Question } from "@/components/ui/confirm-dialog";
import {
  Sheet,
  SheetContent,
  SheetTitle,
  SheetTrigger,
} from "@/components/ui/sheet";
import { createToken, tokensQuery } from "@/lib/api/tokens";
import { CreatedTokenView } from "./created-token-view";
import { NewTokenForm } from "./new-token-form";

/** The button to make a token, and the panel that it opens. It does not close before the token is made, and asks if it is not copied. */
export function NewTokenPanel() {
  const queryClient = useQueryClient();
  const [isOpen, setIsOpen] = useState(false);
  const [isCopied, setIsCopied] = useState(false);
  const [isClosing, setIsClosing] = useState(false);
  const creation = useMutation({
    mutationFn: createToken,
    onSuccess: () => queryClient.invalidateQueries(tokensQuery),
    // the secret is not to stay in memory
    gcTime: 0,
  });
  const isLosable = isOpen && creation.isSuccess && !isCopied;
  const blocker = useBlocker(creation.isPending || isLosable);
  const isLeaving = blocker.state === "blocked";

  function handleOpenChange(shouldOpen: boolean) {
    if (creation.isPending) return;
    if (isLosable) setIsClosing(true);
    else setIsOpen(shouldOpen);
  }

  function cancelClosing() {
    setIsClosing(false);
    blocker.reset?.();
  }

  async function close() {
    setIsOpen(false);
    blocker.proceed?.();
  }

  function clearToken() {
    creation.reset();
    setIsCopied(false);
  }

  return (
    <Sheet open={isOpen} onOpenChange={handleOpenChange}>
      <SheetTrigger asChild>
        <Button>
          <Plus className="mr-2 h-4 w-4" />
          New token
        </Button>
      </SheetTrigger>
      <SheetContent
        aria-describedby={undefined}
        className="overflow-y-auto sm:max-w-lg"
        // a click beside the panel is too easily made
        onInteractOutside={(event) => event.preventDefault()}
        onCloseAutoFocus={clearToken}
      >
        <div className="grid gap-6">
          <SheetTitle>
            {creation.data ? "Copy your token now" : "New token"}
          </SheetTitle>
          {creation.data ? (
            <CreatedTokenView
              token={creation.data}
              onCopy={() => setIsCopied(true)}
              onDone={close}
            />
          ) : (
            <NewTokenForm
              onSubmit={creation.mutate}
              isPending={creation.isPending}
              error={creation.error}
            />
          )}
        </div>
        <Question
          isOpen={isLosable && (isClosing || isLeaving)}
          onOpenChange={cancelClosing}
          title="Close without your token?"
          description="You have not copied it, and it cannot be shown again."
          confirmText="Close"
          onConfirm={close}
        />
      </SheetContent>
    </Sheet>
  );
}
