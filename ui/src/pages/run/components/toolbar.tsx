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

import { PanelBottom, PanelLeft, Play } from "lucide-react";
import type { UseFormReturn } from "react-hook-form";
import { ChipName } from "@/components/chip-name";
import { Button, IconButton } from "@/components/ui/button";
import {
  Form,
  FormControl,
  FormField,
  FormItem,
  FormLabel,
  FormMessage,
} from "@/components/ui/form";
import { Input } from "@/components/ui/input";
import { SelectInput } from "@/components/ui/select-input";
import { StatusBadge } from "@/components/ui/status-badge";
import { type Device, getDeviceStatus } from "@/lib/api/devices";
import { useRunPageStore } from "../run-page-state";
import { PythonDialog } from "./python-dialog";
import type { RunSettings } from "./run-schema";

/** Chooses the chip and the shots for the file in front, and runs it. */
export function Toolbar({
  form,
  chips,
  onRun,
  isRunning,
  isFileOpen,
  isFileLoaded,
  getCircuit,
}: Props) {
  const {
    isSideShown,
    toggleSide,
    splitView,
    setSplitView,
    isPanelShown,
    togglePanel,
  } = useRunPageStore();
  const isCircuitShown = splitView === "circuit";
  const settings = form.watch();
  const chip = chips.find(({ name }) => name === settings.chip);
  const status = chip && getDeviceStatus(chip);

  return (
    <Form {...form}>
      <form
        onSubmit={onRun}
        className="flex flex-wrap items-center gap-x-4 gap-y-2"
      >
        <IconButton
          type="button"
          variant="ghost"
          Icon={PanelLeft}
          tooltip="Files"
          aria-label={isSideShown ? "Hide files" : "Show files"}
          aria-pressed={isSideShown}
          onClick={toggleSide}
        />
        <FormField
          control={form.control}
          name="chip"
          render={({ field }) => (
            <FormItem className="flex items-center gap-2 space-y-0">
              <FormLabel>Chip</FormLabel>
              <FormControl>
                <SelectInput
                  {...field}
                  placeholder="No chips"
                  options={chips.map(({ name, twin_of }) => ({
                    value: name,
                    text: <ChipName name={name} twinOf={twin_of} />,
                  }))}
                />
              </FormControl>
              <FormMessage />
            </FormItem>
          )}
        />
        <FormField
          control={form.control}
          name="shots"
          render={({ field: { onChange, value, ...field } }) => (
            <FormItem className="flex items-center gap-2 space-y-0">
              <FormLabel>Shots</FormLabel>
              <FormControl>
                <Input
                  {...field}
                  type="number"
                  step="any"
                  className="w-28"
                  value={Number.isNaN(value) ? "" : value}
                  onChange={({ target }) => onChange(target.valueAsNumber)}
                />
              </FormControl>
              <FormMessage />
            </FormItem>
          )}
        />
        <Button
          type="submit"
          disabled={status !== "online" || !isFileLoaded || isRunning}
        >
          <Play className="mr-2 h-4 w-4" />
          Run
        </Button>
        {status && status !== "online" && <StatusBadge status={status} />}
        <div className="ml-auto flex items-center gap-2">
          {isFileOpen && (
            <>
              <Button
                id="show-circuit"
                type="button"
                variant="outline"
                className="aria-pressed:bg-accent aria-pressed:text-accent-foreground"
                aria-pressed={isCircuitShown}
                onClick={() => setSplitView(isCircuitShown ? null : "circuit")}
              >
                Circuit
              </Button>
              <PythonDialog settings={settings} getCircuit={getCircuit} />
            </>
          )}
          <IconButton
            type="button"
            variant="ghost"
            Icon={PanelBottom}
            tooltip="Panel"
            aria-label={isPanelShown ? "Hide panel" : "Show panel"}
            aria-pressed={isPanelShown}
            onClick={togglePanel}
          />
        </div>
      </form>
    </Form>
  );
}

interface Props {
  form: UseFormReturn<RunSettings, unknown, RunSettings>;
  chips: Device[];
  onRun: () => void;
  isRunning: boolean;
  isFileOpen: boolean;
  /** Whether the editor has the file in front, which can then be run. */
  isFileLoaded: boolean;
  /** Reads what is in the file in front now. */
  getCircuit: () => { path: string; qasm: string };
}
