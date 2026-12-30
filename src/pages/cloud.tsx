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
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { healthQuery } from "@/lib/api/health";

/** Says which cloud serves these pages. */
export function CloudPage() {
  const { data: health } = useSuspenseQuery(healthQuery);

  return (
    <main className="p-4 sm:p-7">
      <Card className="max-w-md">
        <CardHeader>
          <CardTitle>qrace-cloud</CardTitle>
          <CardDescription>Many chips behind one interface</CardDescription>
        </CardHeader>
        <CardContent>Version {health.version}</CardContent>
      </Card>
    </main>
  );
}
