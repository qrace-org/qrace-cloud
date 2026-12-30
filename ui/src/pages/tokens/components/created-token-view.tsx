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
        Copy it now. It is shown only once.
      </p>
      <CopyableCode label="Token" code={token.secret} onCopy={onCopy} />
      {token.project_id ? (
        <>
          <CopyableCode label="Install" code="pip install qrace" />
          <CopyableCode
            label="Python"
            code={writePython(token)}
            onCopy={onCopy}
          />
        </>
      ) : (
        <CopyableCode
          label="Shell"
          code={writeRequest(token)}
          onCopy={onCopy}
        />
      )}
      <Button onClick={onDone}>Done</Button>
    </>
  );
}

interface Props {
  token: CreatedToken;
  onCopy: () => void;
  onDone: () => void;
}

/** Writes the first lines of a program that runs jobs for the token's project. */
function writePython({ secret }: CreatedToken): string {
  return `from qrace import Provider

provider = Provider(
    "${window.location.origin}/api/v1",
    "${secret}",
)`;
}

/** Writes a request to the API, for a token of no project, which runs no jobs. */
function writeRequest({ secret }: CreatedToken): string {
  return `curl ${window.location.origin}/api/v1/projects \\
  --header "Authorization: Bearer ${secret}"`;
}
