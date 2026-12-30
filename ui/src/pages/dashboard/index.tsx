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
import { Link } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { PageHeader } from "@/components/ui/page-header";
import { useCurrentProject } from "@/hooks/use-current-project";
import { BookingsCard } from "./components/bookings-card";
import { ChipsCard } from "./components/chips-card";
import { DashboardCard } from "./components/dashboard-card";
import { JobsCard } from "./components/jobs-card";

/** Shows at a glance which chips are there, one's next bookings, and one's last jobs. */
export function DashboardPage() {
  const { project } = useCurrentProject();

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader title="Dashboard">
        <Button asChild>
          <Link to="/run">
            <Play className="mr-2 h-4 w-4" />
            Run
          </Link>
        </Button>
      </PageHeader>
      <div className="grid grid-cols-1 items-start gap-6 xl:grid-cols-[2fr_1fr]">
        <ChipsCard />
        <BookingsCard />
      </div>
      {project ? (
        <JobsCard projectId={project.id} />
      ) : (
        <DashboardCard title="Jobs">
          <p className="text-sm text-muted-foreground">No project</p>
        </DashboardCard>
      )}
    </main>
  );
}
