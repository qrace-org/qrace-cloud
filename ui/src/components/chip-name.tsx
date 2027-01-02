// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

import { useQuery } from "@tanstack/react-query";
import { Fragment } from "react";
import { TwinBadge } from "@/components/ui/twin-badge";
import { devicesQuery } from "@/lib/api/devices";

/** The name of a chip, with a badge if it is a digital twin. */
export function ChipName({ name, twinOf }: Props) {
  if (!useIsTwin({ name, twinOf })) return name;
  return (
    <span className="inline-flex flex-wrap items-center gap-x-2 gap-y-1">
      {name}
      <TwinBadge />
    </span>
  );
}

interface Props {
  name: string;
  /** The real chip of a twin, or null for no twin. Without it, the chip that has the name now tells. */
  twinOf?: string | null;
}

/** A question about a chip, as the title of a dialog, with a badge if it is a digital twin. */
export function ChipQuestion({ text, ...chip }: Props & { text: string }) {
  const isTwin = useIsTwin(chip);
  return (
    <>
      {text} {isTwin && <TwinBadge />}
    </>
  );
}

/** The names of several chips, each as above. */
export function ChipNames({ names }: { names: string[] }) {
  return names.map((name, index) => (
    <Fragment key={name}>
      {index > 0 && ", "}
      <ChipName name={name} />
    </Fragment>
  ));
}

function useIsTwin({ name, twinOf }: Props): boolean {
  const { data: chips } = useQuery({
    ...devicesQuery,
    enabled: twinOf === undefined,
  });
  const chip = chips?.find((chip) => chip.name === name);
  return !!(twinOf === undefined ? chip?.twin_of : twinOf);
}
