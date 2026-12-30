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
import { type ComponentProps, forwardRef } from "react";
import { ComboboxInput } from "@/components/ui/combobox-input";
import { Input } from "@/components/ui/input";
import { meQuery } from "@/lib/api/auth";
import { usersQuery } from "@/lib/api/users";

/** A field for the email of a user. Administrators choose it from those that fit what they type. */
export const UserEmailInput = forwardRef<HTMLInputElement, Props>(
  function UserEmailInput(props, ref) {
    const { data: me } = useSuspenseQuery(meQuery);
    const { data: users } = useQuery({ ...usersQuery, enabled: me.is_admin });
    if (!me.is_admin) return <Input ref={ref} {...props} />;
    return (
      <ComboboxInput
        ref={ref}
        suggestions={users?.map(({ email }) => email)}
        {...props}
      />
    );
  },
);

type Props = Omit<ComponentProps<typeof ComboboxInput>, "suggestions">;
