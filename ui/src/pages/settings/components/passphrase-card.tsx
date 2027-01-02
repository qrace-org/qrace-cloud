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

import { useQueryClient, useSuspenseQuery } from "@tanstack/react-query";
import { Trash2 } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useNavigate } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { InfoTooltip } from "@/components/ui/info-tooltip";
import { useLostProjects } from "@/hooks/use-lost-projects";
import {
  deletePassphrase,
  passphraseQuery,
  restorePassphrase,
  replaceRecoveryCode,
  setPassphrase,
} from "@/lib/api/passphrase";
import { formatNames } from "@/lib/api/projects";
import { ChangePassphraseDialog } from "./change-passphrase-dialog";
import { RecoveryCodePanel } from "./recovery-code-panel";

/** Sets one's passphrase, changes it, replaces one that is lost, and deletes it. */
export function PassphraseCard() {
  const { data: state } = useSuspenseQuery(passphraseQuery);
  // the passphrase is set before the panel has shown the recovery code
  const [isSetting, setIsSetting] = useState(false);

  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-1.5">
          Passphrase
          <InfoTooltip label="Passphrase" side="right">
            Opens what is encrypted for you. The cloud does not store it
          </InfoTooltip>
        </CardTitle>
      </CardHeader>
      <CardContent className="grid gap-4 text-sm">
        {state.is_set && !isSetting ? (
          <PassphraseRows />
        ) : (
          <NewPassphraseRow onOpenChange={setIsSetting} />
        )}
      </CardContent>
    </Card>
  );
}

function NewPassphraseRow({ onOpenChange }: NewPassphraseRowProps) {
  return (
    <Row name="Passphrase">
      <RecoveryCodePanel
        label="Set passphrase"
        buttonText="Set"
        title="Set passphrase"
        isNewAsked
        onSubmit={({ passphrase }) => setPassphrase(passphrase)}
        onOpenChange={onOpenChange}
      />
    </Row>
  );
}

interface NewPassphraseRowProps {
  /** Called when its panel opens or closes. */
  onOpenChange: (isOpen: boolean) => void;
}

/** What one can do with the passphrase that one has. */
function PassphraseRows() {
  return (
    <>
      <Row name="Passphrase">
        <ChangePassphraseDialog />
      </Row>
      <Row name="Recovery code">
        <RecoveryCodePanel
          label="Renew recovery code"
          buttonText="Renew"
          title="New recovery code"
          proof="Passphrase"
          isNewAsked={false}
          onSubmit={({ proof }) => replaceRecoveryCode(proof)}
        />
      </Row>
      <Row name="Lost passphrase">
        <RecoveryCodePanel
          label="Recover passphrase"
          buttonText="Recover"
          title="Recover passphrase"
          proof="Recovery code"
          isNewAsked
          onSubmit={({ proof, passphrase }) =>
            restorePassphrase(proof, passphrase)
          }
        />
      </Row>
      <Row name="Delete passphrase">
        <DeletePassphrase />
      </Row>
    </>
  );
}

/** The button to delete one's passphrase. Who alone can open a project with others is sent to confirm one of them first. */
function DeletePassphrase() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const lost = useLostProjects();
  const shared = lost.filter(({ has_others }) => has_others);
  const trigger = (
    <Button variant="destructive-outline" aria-label="Delete passphrase">
      <Trash2 className="mr-2 h-4 w-4" />
      Delete
    </Button>
  );

  async function handleDelete() {
    await deletePassphrase();
    await queryClient.invalidateQueries();
  }

  if (shared.length > 0) {
    return (
      <ConfirmDialog
        trigger={trigger}
        title="Confirm members"
        description={`Nobody else can open ${formatNames(shared)}: confirm another member first, or have it deleted if you have lost the recovery code too.`}
        confirmText="View"
        onConfirm={async () => navigate("/projects")}
      />
    );
  }
  return (
    <ConfirmDialog
      trigger={trigger}
      title="Delete passphrase?"
      description={
        lost.length > 0
          ? `No member can open ${formatNames(lost)} again.`
          : "To open an encrypted project again, another member has to confirm you."
      }
      confirmText="Delete"
      isDestructive
      onConfirm={handleDelete}
    />
  );
}

function Row({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between">
      {name}
      {children}
    </div>
  );
}
