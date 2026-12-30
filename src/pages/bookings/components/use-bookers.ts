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


import { useQuery, useSuspenseQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import { meQuery } from "@/lib/api/auth";
import { usersQuery } from "@/lib/api/users";

/** Finds the emails of all who may have booked, by their ids. There are none but for an administrator. */
export function useBookers(): Map<string, string> {
  const { data: me } = useSuspenseQuery(meQuery);
  const { data: users } = useQuery({ ...usersQuery, enabled: me.is_admin });
  return useMemo(
    () => new Map(users?.map(({ id, email }) => [id, email])),
    [users],
  );
}
