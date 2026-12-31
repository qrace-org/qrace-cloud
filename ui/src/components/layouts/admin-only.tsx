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
import { Outlet } from "react-router-dom";
import { meQuery } from "@/lib/api/auth";
import { CloudError } from "@/lib/api/client";

/** Shows the pages below it to administrators, and an error to others. */
export function AdminOnly() {
  const { data: me } = useSuspenseQuery(meQuery);
  if (!me.is_admin) {
    throw new CloudError(403, "only administrators can view this page");
  }
  return <Outlet />;
}
