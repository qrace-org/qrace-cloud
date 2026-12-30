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
import type { CreatedToken } from "@/lib/api/tokens";

/** Shows a new token, this once, and how a program uses it. */
export function CreatedTokenView({ token, onCopy, onDone }: Props) {
  return (
    <>
      <p className="text-sm">
        It cannot be shown again. If you lose it, delete it and make another.
      </p>
      <CopyableCode label="Your token" code={token.secret} onCopy={onCopy} />
      <CopyableCode
        label="Install what it needs"
        code={`pip install ${token.project_id ? "qrace" : '"qrace[cloud]"'}`}
      />
      <CopyableCode label="In Python" code={writeExample(token)} onCopy={onCopy} />
      <Button onClick={onDone}>I have copied it</Button>
    </>
  );
}

interface Props {
  token: CreatedToken;
  onCopy: () => void;
  onDone: () => void;
}

/** Writes the first lines of a program: one that runs jobs, if the token has a project for them. */
function writeExample({ project_id, secret }: CreatedToken): string {
  const { origin } = window.location;
  return project_id
    ? `from qrace import Provider

provider = Provider(
    "${origin}/api/v1",
    "${secret}",
)`
    : `from qrace.cloud import Cloud

cloud = Cloud(
    "${origin}",
    "${secret}",
)`;
}
