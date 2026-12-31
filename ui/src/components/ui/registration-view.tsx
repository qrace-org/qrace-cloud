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

import { Button } from "@/components/ui/button";
import { CopyableCode } from "@/components/ui/copyable-code";
import { DetailItem } from "@/components/ui/detail-item";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import { useIsPast } from "@/hooks/use-is-past";
import type { Registration } from "@/lib/api/devices";

const OWN_COMPUTER = ["localhost", "127.0.0.1", "[::1]"];

/** Shows the command that registers the runner of a chip, this once, and whether it was run. */
export function RegistrationView({
  registration,
  isRegistered,
  onDone,
}: Props) {
  const isExpired = useIsPast(registration.expires_at);
  const status = isExpired ? "expired" : "pending";

  return (
    <>
      <p className="text-sm">
        Copy the command now. It is shown only once.
      </p>
      <CopyableCode
        label="Command"
        info="Run it on the chip's computer"
        code={writeCommand(registration)}
      />
      <dl className="grid gap-3 text-sm">
        <DetailItem label="Status">
          <StatusBadge status={isRegistered ? "registered" : status} />
        </DetailItem>
        {!isRegistered && (
          <DetailItem label="Expiry">
            <RelativeTime time={registration.expires_at} />
          </DetailItem>
        )}
      </dl>
      <Button onClick={onDone}>Done</Button>
    </>
  );
}

interface Props {
  registration: Registration;
  isRegistered: boolean;
  onDone: () => void;
}

/** Writes the command with the address by which this page was reached, as the runner has to reach it too. */
function writeCommand({ token, fingerprint }: Registration): string {
  const { origin, hostname } = window.location;
  // on one's own computer nobody needs a service, which only root makes
  const program = OWN_COMPUTER.includes(hostname)
    ? "qrace-runner"
    : "sudo qrace-runner";
  return `${program} register --url ${origin} --token ${token} --fingerprint ${fingerprint}`;
}
