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

import { useQuery, useSuspenseQuery } from "@tanstack/react-query";
import { ChipNames } from "@/components/chip-name";
import { DetailItem } from "@/components/ui/detail-item";
import { devicesQuery } from "@/lib/api/devices";
import { getEncryptionQuery } from "@/lib/api/encryption";
import { POLL_MILLISECONDS, type Project } from "@/lib/api/projects";
import { EXPLANATIONS } from "@/lib/explanations";
import { EncryptionSwitch } from "./encryption-switch";

/** Shows in the details of a project whether it is encrypted, and lets its owner change that. */
export function EncryptionItem({ project, isOwner }: Props) {
  return (
    <>
      <DetailItem label="Encryption" info={EXPLANATIONS.encryption}>
        {isOwner && <EncryptionSwitch project={project} />}
        {!isOwner && (project.is_encrypted ? "Enabled" : "Disabled")}
      </DetailItem>
      {project.has_clear_copies && <ClearCopies projectId={project.id} />}
    </>
  );
}

interface Props {
  project: Project;
  isOwner: boolean;
}

/** Says for what it waits until all jobs from before are encrypted or deleted. */
function ClearCopies({ projectId }: { projectId: string }) {
  const { data: chips } = useSuspenseQuery(devicesQuery);
  const { data: encryption } = useQuery({
    ...getEncryptionQuery(projectId),
    refetchInterval: POLL_MILLISECONDS,
  });
  const offline = chips.filter(
    ({ name, is_online }) =>
      !is_online && encryption?.devices_with_copies.includes(name),
  );

  return (
    <DetailItem
      label="Waiting for"
      info="Jobs from before are encrypted, and deleted at their chips as soon as each is online"
    >
      {offline.length === 0 && "Jobs"}
      {offline.length > 0 && (
        <>
          <ChipNames names={offline.map(({ name }) => name)} /> (offline)
        </>
      )}
    </DetailItem>
  );
}
