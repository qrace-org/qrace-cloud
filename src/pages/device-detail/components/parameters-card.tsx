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


import { useState } from "react";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { InfoTooltip } from "@/components/ui/info-tooltip";
import { RelativeTime } from "@/components/ui/relative-time";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import type { Calibration, Device } from "@/lib/api/devices";
import { EXPLANATIONS } from "@/lib/explanations";
import { ChipMap } from "./chip-map";
import { ParameterTitle } from "./parameter-title";
import {
  getMeasuredParameters,
  getPoints,
  PARAMETERS,
  type Parameter,
} from "./parameter-values";
import { ParametersBarChart } from "./parameters-bar-chart";
import { ParametersTable } from "./parameters-table";

const PARAMETER_EXPLANATIONS: Partial<Record<Parameter, string>> = {
  t1_decoherence: EXPLANATIONS.T1,
  t2_decoherence: EXPLANATIONS.T2,
};

/** Draws the chip, and shows its measured parameters: on the drawing, as bars and in a table. */
export function ParametersCard({ device, calibration }: Props) {
  const qubits = calibration?.qubits ?? [];
  const parameters = getMeasuredParameters(qubits);
  const [view, setView] = useState("map");
  const [chosen, setChosen] = useState<Parameter>();
  const parameter = parameters.find((name) => name === chosen) ?? parameters[0];
  const explanation = parameter && PARAMETER_EXPLANATIONS[parameter];
  const points = parameter && getPoints(qubits, parameter);
  const isOneShown = view !== "table" || parameters.length === 1;

  return (
    <Card>
      <Tabs value={view} onValueChange={setView}>
        <CardHeader className="flex-row flex-wrap items-center justify-between gap-4 space-y-0">
          <div className="grid gap-1.5">
            {parameter && isOneShown ? (
              <div className="flex items-center gap-2">
                <ParameterTitle
                  parameters={parameters}
                  value={parameter}
                  onValueChange={setChosen}
                />
                {explanation && (
                  <InfoTooltip label={PARAMETERS[parameter]}>
                    {explanation}
                  </InfoTooltip>
                )}
              </div>
            ) : (
              <CardTitle>Chip parameters</CardTitle>
            )}
            <CardDescription>
              {calibration && parameter ? (
                <>
                  Last calibrated{" "}
                  <RelativeTime time={calibration.last_calibrated} />
                </>
              ) : (
                "This chip has no measured parameters yet"
              )}
            </CardDescription>
          </div>
          <TabsList>
            <TabsTrigger value="map">Map</TabsTrigger>
            <TabsTrigger value="bars" disabled={!points}>
              Bars
            </TabsTrigger>
            <TabsTrigger value="table" disabled={!points}>
              Table
            </TabsTrigger>
          </TabsList>
        </CardHeader>
        <CardContent>
          <TabsContent value="map">
            <ChipMap device={device} parameter={parameter} points={points} />
          </TabsContent>
          {points && (
            <>
              <TabsContent value="bars">
                <ParametersBarChart parameter={parameter} points={points} />
              </TabsContent>
              <TabsContent value="table">
                <ParametersTable qubits={qubits} parameters={parameters} />
              </TabsContent>
            </>
          )}
        </CardContent>
      </Tabs>
    </Card>
  );
}

interface Props {
  device: Device;
  /** Null if the chip was never calibrated. */
  calibration: Calibration | null;
}
