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

import { useQueryClient } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { SecretPanel } from "@/components/secret-panel";
import { Button } from "@/components/ui/button";
import { type NewToken, createToken, tokensQuery } from "@/lib/api/tokens";
import { CreatedTokenView } from "./created-token-view";
import { NewTokenForm } from "./new-token-form";

/** The button to make a token, and the panel that it opens. */
export function NewTokenPanel() {
  const queryClient = useQueryClient();

  async function handleSubmit(token: NewToken) {
    const created = await createToken(token);
    queryClient.invalidateQueries(tokensQuery);
    return created;
  }

  return (
    <SecretPanel
      trigger={
        <Button>
          <Plus className="mr-2 h-4 w-4" />
          New token
        </Button>
      }
      title="New token"
      secretTitle="Token created"
      warning="The token cannot be shown again."
      onSubmit={handleSubmit}
      renderForm={(props) => <NewTokenForm {...props} />}
      renderSecret={({ secret, ...props }) => (
        <CreatedTokenView token={secret} {...props} />
      )}
    />
  );
}
