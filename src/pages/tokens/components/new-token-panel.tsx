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
import { Button } from "@/components/ui/button";
import {
  Sheet,
  SheetContent,
  SheetTitle,
  SheetTrigger,
} from "@/components/ui/sheet";
import { createToken, tokensQuery } from "@/lib/api/tokens";
import { CreatedTokenView } from "./created-token-view";
import { NewTokenForm } from "./new-token-form";

/** The button to make a token, and the panel that it opens. The token is there until the panel is closed. */
export function NewTokenPanel() {
  return (
    <Sheet>
      <SheetTrigger asChild>
        <Button>
          <Plus className="mr-2 h-4 w-4" />
          New token
        </Button>
      </SheetTrigger>
      <SheetContent
        aria-describedby={undefined}
        className="overflow-y-auto sm:max-w-lg"
        // a click beside the panel would lose the token
        onInteractOutside={(event) => event.preventDefault()}
      >
        <PanelContent />
      </SheetContent>
    </Sheet>
  );
}

function PanelContent() {
  const queryClient = useQueryClient();
  const creation = useMutation({
    mutationFn: createToken,
    onSuccess: () => queryClient.invalidateQueries(tokensQuery),
    // the secret is not to stay in memory
    gcTime: 0,
  });

  return (
    <div className="grid gap-6">
      <SheetTitle>
        {creation.data ? "Copy your token now" : "New token"}
      </SheetTitle>
      {creation.data ? (
        <CreatedTokenView token={creation.data} />
      ) : (
        <NewTokenForm
          onSubmit={creation.mutate}
          isPending={creation.isPending}
          error={creation.error}
        />
      )}
    </div>
  );
}
