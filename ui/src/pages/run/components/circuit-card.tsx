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

import { Play } from "lucide-react";
import { useMemo } from "react";
import type { UseFormReturn } from "react-hook-form";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { CopyableCode } from "@/components/ui/copyable-code";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { Input } from "@/components/ui/input";
import { QasmEditor, type QasmError } from "@/components/ui/qasm-editor";
import { SelectInput } from "@/components/ui/select-input";
import { StatusBadge } from "@/components/ui/status-badge";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { type Device, getDeviceStatus } from "@/lib/api/devices";
import { FaultyCircuitError, type Run } from "@/lib/api/jobs";
import { writePython } from "./write-python";

const MAX_NAME_LENGTH = 64;

/** The form in which one writes a circuit, chooses the chip for it, and runs it. */
export function CircuitCard({
  form,
  chips,
  isProjectChosen,
  onRun,
  isRunning,
  error,
}: Props) {
  const run = form.watch();
  const chip = chips.find(({ name }) => name === run.chip);
  const status = chip && getDeviceStatus(chip);
  const isReady = status === "online" && isProjectChosen && !isRunning;
  const errors = useMemo(() => findErrors(error), [error]);
  const submit = form.handleSubmit((run) => isReady && onRun(run));

  return (
    <Card>
      <CardHeader>
        <CardTitle>Circuit</CardTitle>
      </CardHeader>
      <CardContent>
        <Form {...form}>
          <form onSubmit={submit} className="grid grid-cols-1 gap-4">
            <div className="grid items-start gap-4 sm:grid-cols-3">
              <FormRow control={form.control} name="chip" label="Chip">
                {(field) => (
                  <SelectInput
                    {...field}
                    placeholder="No chips"
                    options={chips.map(({ name }) => ({
                      value: name,
                      text: name,
                    }))}
                  />
                )}
              </FormRow>
              <FormRow control={form.control} name="name" label="Name">
                {(field) => <Input {...field} maxLength={MAX_NAME_LENGTH} />}
              </FormRow>
              <FormRow control={form.control} name="shots" label="Shots">
                {({ onChange, value, ...field }) => (
                  <Input
                    {...field}
                    type="number"
                    step="any"
                    value={Number.isNaN(value) ? "" : value}
                    onChange={({ target }) => onChange(target.valueAsNumber)}
                  />
                )}
              </FormRow>
            </div>
            <Tabs defaultValue="qasm">
              <TabsList>
                <TabsTrigger value="qasm">OpenQASM</TabsTrigger>
                <TabsTrigger value="python">Python</TabsTrigger>
              </TabsList>
              <TabsContent value="qasm">
                <QasmEditor
                  value={run.qasm}
                  onChange={(qasm) => form.setValue("qasm", qasm)}
                  onRun={submit}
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
            <div className="flex items-center justify-end gap-4 text-sm text-muted-foreground">
              {!isProjectChosen && "No project"}
              {status && status !== "online" && <StatusBadge status={status} />}
              <Button type="submit" disabled={!isReady}>
                <Play className="mr-2 h-4 w-4" />
                Run
              </Button>
            </div>
          </form>
        </Form>
      </CardContent>
    </Card>
  );
}

interface Props {
  form: UseFormReturn<Run, unknown, Run>;
  chips: Device[];
  /** Whether there is a project whose time a job can take. */
  isProjectChosen: boolean;
  onRun: (run: Run) => void;
  isRunning: boolean;
  /** Why the last circuit does not run. */
  error: Error | null;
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
