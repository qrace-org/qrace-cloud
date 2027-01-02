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

import { useQueryClient } from "@tanstack/react-query";
import type { ComponentProps } from "react";
import { SecretPanel } from "@/components/secret-panel";
import { Button } from "@/components/ui/button";
import { CopyableCode } from "@/components/ui/copyable-code";
import { passphraseQuery } from "@/lib/api/passphrase";
import { PassphraseForm, type PassphraseInput } from "./passphrase-form";

/** A button, and the panel that it opens: a form for one's passphrase, and then the recovery code, this once. */
export function RecoveryCodePanel({
  label,
  buttonText,
  title,
  proof,
  isNewAsked,
  onSubmit,
  onOpenChange,
}: Props) {
  const queryClient = useQueryClient();

  async function handleSubmit(input: PassphraseInput) {
    const code = await onSubmit(input);
    queryClient.invalidateQueries(passphraseQuery);
    return code;
  }

  return (
    <SecretPanel
      trigger={
        <Button variant="outline" aria-label={label}>
          {buttonText}
        </Button>
      }
      title={title}
      secretTitle="Recovery code"
      warning="The recovery code cannot be shown again."
      onSubmit={handleSubmit}
      onOpenChange={onOpenChange}
      renderForm={(props) => (
        <PassphraseForm
          {...props}
          proof={proof}
          isNewAsked={isNewAsked}
          submitText={buttonText}
        />
      )}
      renderSecret={({ secret, onCopy, onDone }) => (
        <>
          <p className="text-sm">Copy it now. It is shown only once.</p>
          <CopyableCode label="Code" code={secret} onCopy={onCopy} />
          <Button onClick={onDone}>Done</Button>
        </>
      )}
    />
  );
}

interface Props extends Pick<
  ComponentProps<typeof PassphraseForm>,
  "proof" | "isNewAsked"
> {
  /** What the button does, for screen readers. */
  label: string;
  buttonText: string;
  title: string;
  /** Does it, and gives the recovery code. */
  onSubmit: (input: PassphraseInput) => Promise<string>;
  /** Called when the panel opens or closes. */
  onOpenChange?: (isOpen: boolean) => void;
}
