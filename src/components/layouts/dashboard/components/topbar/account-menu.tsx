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


import { useMutation, useSuspenseQuery } from "@tanstack/react-query";
import { UserRound } from "lucide-react";
import { IconButton } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { logOut, meQuery } from "@/lib/api/auth";

/** Says who is signed in, and signs them out. */
export function AccountMenu() {
  const { data: me } = useSuspenseQuery(meQuery);
  const { mutate: signOut } = useMutation({
    mutationFn: logOut,
    // a page that is loaded anew has forgotten all that it knew of the person
    onSuccess: () => window.location.assign("/login"),
    throwOnError: true,
  });

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <IconButton
          variant="outline"
          className="rounded-full bg-card"
          Icon={UserRound}
          aria-label="Account"
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <DropdownMenuLabel>{me.email}</DropdownMenuLabel>
        <DropdownMenuSeparator />
        <DropdownMenuItem onSelect={() => signOut()}>Sign out</DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
