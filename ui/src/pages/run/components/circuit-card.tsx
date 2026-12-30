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

import { useSuspenseQuery } from "@tanstack/react-query";
import { Play } from "lucide-react";
import { useMemo } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { CopyableCode } from "@/components/ui/copyable-code";
import { ErrorText } from "@/components/ui/error-text";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { QasmEditor, type QasmError } from "@/components/ui/qasm-editor";
import { SelectInput } from "@/components/ui/select-input";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { devicesQuery, getDeviceStatus } from "@/lib/api/devices";
import { FaultyCircuitError, type Run } from "@/lib/api/jobs";
import { useDraft } from "../draft";
import { writePython } from "./write-python";

const MAX_NAME_LENGTH = 64;

/** Where one writes a circuit, chooses the chip for it, and runs it. */
export function CircuitCard({ onRun, onChange, isRunning, error }: Props) {
  const { data: chips } = useSuspenseQuery(devicesQuery);
  const { draft, changeDraft } = useDraft();
  const chip =
    chips.find(({ name }) => name === draft.chip) ??
    chips.find(({ is_online }) => is_online) ??
    chips[0];
  const status = chip && getDeviceStatus(chip);
  const run: Run = { ...draft, chip: chip?.name ?? "" };
  const isReady = status === "online" && isComplete(run) && !isRunning;
  const errors = useMemo(() => findErrors(error), [error]);

  function handleChange(change: Partial<Run>) {
    changeDraft(change);
    onChange();
  }

  function handleRun() {
    if (isReady) onRun(run);
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>Circuit</CardTitle>
      </CardHeader>
      <CardContent className="grid grid-cols-1 gap-4">
        <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
          <div className="col-span-2 grid gap-2">
            <Label htmlFor="chip">Chip</Label>
            <SelectInput
              id="chip"
              value={run.chip}
              onChange={(chip) => handleChange({ chip })}
              placeholder="No chips"
              options={chips.map((chip) => ({
                value: chip.name,
                text: describeChip(chip),
              }))}
            />
          </div>
          <div className="grid gap-2">
            <Label htmlFor="name">Name</Label>
            <Input
              id="name"
              value={run.name}
              maxLength={MAX_NAME_LENGTH}
              onChange={({ target }) => handleChange({ name: target.value })}
            />
          </div>
          <div className="grid gap-2">
            <Label htmlFor="shots">Shots</Label>
            <Input
              id="shots"
              type="number"
              min={1}
              value={run.shots || ""}
              onChange={({ target }) =>
                handleChange({ shots: Number(target.value) })
              }
            />
          </div>
        </div>
        <Tabs defaultValue="qasm">
          <TabsList>
            <TabsTrigger value="qasm">OpenQASM</TabsTrigger>
            <TabsTrigger value="python">Python</TabsTrigger>
          </TabsList>
          <TabsContent value="qasm">
            <QasmEditor
              value={run.qasm}
              onChange={(qasm) => handleChange({ qasm })}
              onRun={handleRun}
              numberOfQubits={chip?.number_of_qubits}
              errors={errors}
              className="h-80 rounded-md border"
            />
          </TabsContent>
          <TabsContent value="python">
            <CopyableCode label="Python" code={writePython(run)} />
          </TabsContent>
        </Tabs>
        <ErrorText error={error} />
        <div className="flex items-center justify-end gap-4">
          {status && status !== "online" && (
            <span className="text-sm text-muted-foreground">Chip {status}</span>
          )}
          <Button onClick={handleRun} disabled={!isReady}>
            <Play className="mr-2 h-4 w-4" />
            Run
          </Button>
        </div>
      </CardContent>
    </Card>
  );
}

interface Props {
  onRun: (run: Run) => void;
  /** Called with every change of the circuit, after which its error is not that of the one that is shown. */
  onChange: () => void;
  isRunning: boolean;
  /** Why the last circuit does not run. */
  error: Error | null;
}

function isComplete({ name, qasm, shots }: Run): boolean {
  return !!name.trim() && !!qasm.trim() && Number.isInteger(shots) && shots > 0;
}

function describeChip(chip: Parameters<typeof getDeviceStatus>[0]): string {
  const status = getDeviceStatus(chip);
  return status === "online" ? chip.name : `${chip.name} (${status})`;
}

/** Finds what the editor marks. It counts columns from 1, and the cloud from 0. */
function findErrors(error: Error | null): QasmError[] {
  if (!(error instanceof FaultyCircuitError)) return [];
  return error.faults.map(({ message, line, column }) => ({
    message,
    line,
    column: (column ?? 0) + 1,
  }));
}
