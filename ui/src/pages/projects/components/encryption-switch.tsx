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

import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { Link } from "react-router-dom";
import { UnlockForm } from "@/components/unlock-form";
import { Button } from "@/components/ui/button";
import { Question } from "@/components/ui/confirm-dialog";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Switch } from "@/components/ui/switch";
import { setEncryption } from "@/lib/api/encryption";
import { passphraseQuery } from "@/lib/api/passphrase";
import { privacyQuery } from "@/lib/api/privacy";
import type { Project } from "@/lib/api/projects";
import { formatDays } from "@/lib/time";

/** Turns the encryption of a project on and off, after a question. Whoever has not given their passphrase does that first. */
export function EncryptionSwitch({ project }: Props) {
  const queryClient = useQueryClient();
  const { data: passphrase } = useQuery(passphraseQuery);
  const { data: privacy } = useQuery(privacyQuery);
  const [isAsked, setIsAsked] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const { id, name, is_encrypted } = project;
  const isUnlocked = passphrase?.is_unlocked ?? false;

  async function handleConfirm() {
    await setEncryption(id, !is_encrypted);
    // its files and jobs open in another way now
    await queryClient.invalidateQueries();
  }

  return (
    <>
      <Switch
        ref={toggle}
        aria-label="Encryption"
        checked={is_encrypted}
        disabled={!passphrase}
        onCheckedChange={() => setIsAsked(true)}
      />
      <Dialog open={isAsked && !isUnlocked} onOpenChange={setIsAsked}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Passphrase required</DialogTitle>
            <DialogDescription>
              It opens your encrypted projects in this browser.
            </DialogDescription>
          </DialogHeader>
          {passphrase?.is_set ? (
            <UnlockForm />
          ) : (
            <Button asChild>
              <Link to="/settings">Set passphrase</Link>
            </Button>
          )}
        </DialogContent>
      </Dialog>
      <Question
        isOpen={isAsked && isUnlocked}
        onOpenChange={setIsAsked}
        opener={toggle}
        onConfirm={handleConfirm}
        {...(is_encrypted
          ? {
              title: `Stop encrypting project “${name}”?`,
              description:
                "Whoever runs the cloud can then read its files, jobs and results.",
              confirmText: "Stop encrypting",
              isDestructive: true,
            }
          : {
              title: `Encrypt project “${name}”?`,
              description: describeEncryption(
                privacy?.device_retention.job_days,
              ),
              confirmText: "Encrypt",
            })}
      />
    </>
  );
}

interface Props {
  project: Project;
}

/** Says what it means to encrypt a project, and what stays readable. */
function describeEncryption(copyDays?: number | null) {
  const time =
    copyDays == null ? "for some time" : `for up to ${formatDays(copyDays)}`;
  return [
    "Only its members can then open it, once you have confirmed each of them, and its tokens have to be made anew.",
    "If all lose their passphrases and recovery codes, nobody can.",
    "Old backups stay readable, as do logs of chips and what disks have not yet written over.",
    `The computer of a chip may keep a copy of deleted jobs ${time}.`,
  ].join(" ");
}
