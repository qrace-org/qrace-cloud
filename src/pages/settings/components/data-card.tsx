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


import {
  useMutation,
  useQueryClient,
  useSuspenseQuery,
} from "@tanstack/react-query";
import { Download } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { ErrorText } from "@/components/ui/error-text";
import { InfoTooltip } from "@/components/ui/info-tooltip";
import { Switch } from "@/components/ui/switch";
import { meQuery, MY_DATA_ADDRESS, setInStatistics } from "@/lib/api/auth";

/** Chooses whether one is told apart in the statistics, and gives all that the cloud holds about one. */
export function DataCard() {
  const queryClient = useQueryClient();
  const { data: me } = useSuspenseQuery(meQuery);
  const { mutate, variables, isPending, error } = useMutation({
    mutationFn: setInStatistics,
    onSettled: () => queryClient.invalidateQueries(meQuery),
  });

  return (
    <Card>
      <CardHeader>
        <CardTitle>Data</CardTitle>
      </CardHeader>
      <CardContent className="grid gap-4 text-sm">
        <div className="flex items-center justify-between">
          <span className="flex items-center gap-1.5">
            Statistics
            <InfoTooltip label="Statistics" side="right">
              Whether they show which jobs are of the same user. They never
              have your name.
            </InfoTooltip>
          </span>
          <Switch
            aria-label="Statistics"
            checked={isPending ? variables : me.is_in_statistics}
            onCheckedChange={(isOn) => mutate(isOn)}
          />
        </div>
        <ErrorText error={error} />
        <div className="flex items-center justify-between">
          Personal data
          <Button variant="outline" asChild>
            <a href={MY_DATA_ADDRESS} download="qrace-data.json">
              <Download className="mr-2 h-4 w-4" />
              Export
            </a>
          </Button>
        </div>
      </CardContent>
    </Card>
  );
}
