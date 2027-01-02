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

import { useMutation } from "@tanstack/react-query";
import { CirclePause, CirclePlay } from "lucide-react";
import { type ReactNode, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Question } from "@/components/ui/confirm-dialog";
import { ErrorText } from "@/components/ui/error-text";

/** The button to disable something, which asks first, or to enable it again. */
export function EnableButton({
  isEnabled,
  title,
  description,
  onChange,
}: Props) {
  const button = useRef<HTMLButtonElement>(null);
  const [isAsking, setIsAsking] = useState(false);
  const enabling = useMutation({ mutationFn: () => onChange(true) });
  const Icon = isEnabled ? CirclePause : CirclePlay;

  return (
    <>
      <Button
        ref={button}
        variant="outline"
        disabled={enabling.isPending}
        onClick={() => (isEnabled ? setIsAsking(true) : enabling.mutate())}
      >
        <Icon className="mr-2 h-4 w-4" />
        {isEnabled ? "Disable" : "Enable"}
      </Button>
      <ErrorText error={enabling.error} />
      <Question
        isOpen={isAsking}
        onOpenChange={setIsAsking}
        title={title}
        description={description}
        confirmText="Disable"
        onConfirm={() => onChange(false)}
        opener={button}
      />
    </>
  );
}

interface Props {
  isEnabled: boolean;
  /** The question before it is disabled, as "Disable this chip?". */
  title: ReactNode;
  /** What happens when it is disabled, in one sentence. */
  description: string;
  onChange: (isEnabled: boolean) => Promise<void>;
}
