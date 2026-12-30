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
import { RelativeTime } from "@/components/ui/relative-time";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import type { Calibration, Device } from "@/lib/api/devices";
import { CalibrationBarChart } from "./calibration-bar-chart";
import { CalibrationDataTable } from "./calibration-data-table";
import {
  getMeasuredProperties,
  getPoints,
  type Property,
} from "./calibration-values";
import { ChipMap } from "./chip-map";
import { PropSelector } from "./prop-selector";

/** Draws the chip, and shows what its last calibration found: on the drawing, as bars and in a table. */
export function CalibrationCard({ device, calibration }: Props) {
  const qubits = calibration?.qubits ?? [];
  const properties = getMeasuredProperties(qubits);
  const [view, setView] = useState("map");
  const [chosen, setChosen] = useState<Property>();
  const property = properties.find((name) => name === chosen) ?? properties[0];
  const points = property && getPoints(qubits, property);

  return (
    <Card>
      <Tabs value={view} onValueChange={setView}>
        <CardHeader className="flex-row flex-wrap items-center justify-between gap-4 space-y-0">
          <div className="grid gap-1.5">
            <CardTitle>Calibration</CardTitle>
            <CardDescription>
              {calibration ? (
                <>
                  Calibrated <RelativeTime time={calibration.last_calibrated} />
                </>
              ) : (
                "Not calibrated yet"
              )}
            </CardDescription>
          </div>
          <div className="flex flex-wrap items-center gap-3">
            {property && view !== "table" && (
              <PropSelector
                properties={properties}
                value={property}
                onValueChange={setChosen}
              />
            )}
            <TabsList>
              <TabsTrigger value="map">Map</TabsTrigger>
              <TabsTrigger value="bars" disabled={!points}>
                Bars
              </TabsTrigger>
              <TabsTrigger value="table" disabled={!points}>
                Table
              </TabsTrigger>
            </TabsList>
          </div>
        </CardHeader>
        <CardContent>
          <TabsContent value="map">
            <ChipMap device={device} property={property} points={points} />
          </TabsContent>
          {points && (
            <>
              <TabsContent value="bars">
                <CalibrationBarChart property={property} points={points} />
              </TabsContent>
              <TabsContent value="table">
                <CalibrationDataTable qubits={qubits} properties={properties} />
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
