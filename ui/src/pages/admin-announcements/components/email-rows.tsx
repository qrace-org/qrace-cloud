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

import { Plus, X } from "lucide-react";
import { type Control, useFieldArray } from "react-hook-form";
import { Button, IconButton } from "@/components/ui/button";
import { FormRow } from "@/components/ui/form-row";
import { UserEmailInput } from "@/components/ui/user-email-input";
import type {
  AnnouncementInput,
  AnnouncementValues,
} from "./announcement-schema";

/** The fields for the emails of those whom an announcement is for. There is always one. */
export function EmailRows({ control }: Props) {
  const { fields, append, remove } = useFieldArray({ control, name: "emails" });

  return (
    <div className="grid gap-4">
      {fields.map(({ id }, index) => (
        <div key={id} className="flex items-end gap-2">
          <div className="grow">
            <FormRow
              control={control}
              name={`emails.${index}.email`}
              label={index === 0 ? "Email" : `Email ${index + 1}`}
            >
              {(field) => <UserEmailInput {...field} />}
            </FormRow>
          </div>
          {fields.length > 1 && (
            <IconButton
              type="button"
              variant="ghost"
              Icon={X}
              tooltip="Remove"
              aria-label={`Remove email ${index + 1}`}
              onClick={() => remove(index)}
            />
          )}
        </div>
      ))}
      <Button
        type="button"
        variant="outline"
        size="sm"
        className="w-fit"
        aria-label="Add email"
        onClick={() => append({ email: "" })}
      >
        <Plus className="mr-1.5 h-4 w-4" />
        Add
      </Button>
    </div>
  );
}

interface Props {
  control: Control<AnnouncementInput, unknown, AnnouncementValues>;
}
