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

import { Button } from "@/components/ui/button";
import { CopyableCode } from "@/components/ui/copyable-code";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import type { RunSettings } from "./run-schema";
import { writePython } from "./write-python";

/** The button that shows how to run the same circuit from Python. */
export function PythonDialog({ settings, getCircuit }: Props) {
  return (
    <Dialog>
      <DialogTrigger asChild>
        <Button type="button" variant="outline">
          Python
        </Button>
      </DialogTrigger>
      <DialogContent
        aria-describedby={undefined}
        className="max-h-[85dvh] max-w-2xl overflow-y-auto"
      >
        <DialogHeader>
          <DialogTitle>Python</DialogTitle>
        </DialogHeader>
        <Program settings={settings} getCircuit={getCircuit} />
      </DialogContent>
    </Dialog>
  );
}

interface Props {
  settings: RunSettings;
  /** Reads the circuit as it is when the dialog opens. */
  getCircuit: () => { path: string; qasm: string };
}

function Program({ settings, getCircuit }: Props) {
  const { path, qasm } = getCircuit();
  const code = writePython({ ...settings, qasm }, path);
  return <CopyableCode label="Program" code={code} />;
}
