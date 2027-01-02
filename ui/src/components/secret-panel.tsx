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

import { useMutation } from "@tanstack/react-query";
import { type ReactElement, type ReactNode, useState } from "react";
import { useBeforeUnload, useBlocker } from "react-router-dom";
import { Question } from "@/components/ui/confirm-dialog";
import {
  Sheet,
  SheetContent,
  SheetTitle,
  SheetTrigger,
} from "@/components/ui/sheet";

/**
 * A button, and the panel that it opens: a form, and then the secret that it makes, this once. The panel does not close before the
 * secret is made, and asks if it is not copied.
 */
export function SecretPanel<Input, Secret>({
  trigger,
  title,
  secretTitle,
  warning,
  onSubmit,
  onOpenChange,
  renderForm,
  renderSecret,
}: Props<Input, Secret>) {
  const [isOpen, setIsOpen] = useState(false);
  const [isCopied, setIsCopied] = useState(false);
  const [isClosing, setIsClosing] = useState(false);
  const creation = useMutation({
    mutationFn: onSubmit,
    // the secret is not to stay in memory
    gcTime: 0,
    // without a network it fails, and does not wait for one
    networkMode: "always",
  });
  const isLosable = isOpen && creation.isSuccess && !isCopied;

  function handleOpenChange(shouldOpen: boolean) {
    if (creation.isPending) return;
    if (isLosable) setIsClosing(true);
    else updateOpen(shouldOpen);
  }

  function updateOpen(shouldOpen: boolean) {
    setIsOpen(shouldOpen);
    onOpenChange?.(shouldOpen);
  }

  function close() {
    setIsClosing(false);
    updateOpen(false);
  }

  function clearSecret() {
    creation.reset();
    setIsCopied(false);
  }

  return (
    <Sheet open={isOpen} onOpenChange={handleOpenChange}>
      <SheetTrigger asChild>{trigger}</SheetTrigger>
      <SheetContent
        aria-describedby={undefined}
        className="overflow-y-auto sm:max-w-lg"
        // a click beside the panel is too easily made
        onInteractOutside={(event) => event.preventDefault()}
        onCloseAutoFocus={clearSecret}
      >
        <div className="grid gap-6">
          <SheetTitle>{creation.data ? secretTitle : title}</SheetTitle>
          {creation.data
            ? renderSecret({
                secret: creation.data,
                onCopy: () => setIsCopied(true),
                onDone: close,
              })
            : renderForm({
                onSubmit: creation.mutate,
                isPending: creation.isPending,
                error: creation.error,
              })}
        </div>
        {(creation.isPending || isLosable) && (
          <LeaveGuard
            isLosable={isLosable}
            isClosing={isClosing}
            warning={warning}
            onStay={() => setIsClosing(false)}
            onClose={close}
          />
        )}
      </SheetContent>
    </Sheet>
  );
}

/**
 * Keeps one on the page while a secret is made or not copied, and asks before it is lost. It is there only then, as the router
 * listens to one guard alone, and a page may have several panels.
 */
function LeaveGuard({
  isLosable,
  isClosing,
  warning,
  onStay,
  onClose,
}: LeaveGuardProps) {
  const blocker = useBlocker(true);
  useBeforeUnload((event) => event.preventDefault());

  function cancelLeaving() {
    onStay();
    blocker.reset?.();
  }

  async function handleConfirm() {
    onClose();
    blocker.proceed?.();
  }

  return (
    <Question
      isOpen={isLosable && (isClosing || blocker.state === "blocked")}
      onOpenChange={cancelLeaving}
      title="Close without copying?"
      description={warning}
      confirmText="Close"
      onConfirm={handleConfirm}
    />
  );
}

interface LeaveGuardProps {
  /** Whether the secret is there, and not copied. */
  isLosable: boolean;
  /** Whether one is about to close the panel. */
  isClosing: boolean;
  warning: string;
  onStay: () => void;
  onClose: () => void;
}

interface Props<Input, Secret> {
  /** The button that opens the panel. */
  trigger: ReactElement;
  title: string;
  /** The title once the secret is there. */
  secretTitle: string;
  /** What is lost if it is not copied, in one sentence. */
  warning: string;
  /** Makes the secret of what the form has. */
  onSubmit: (input: Input) => Promise<Secret>;
  /** Called when it opens or closes. The secret goes with the panel, so keep that until then. */
  onOpenChange?: (isOpen: boolean) => void;
  renderForm: (props: FormProps<Input>) => ReactNode;
  renderSecret: (props: SecretProps<Secret>) => ReactNode;
}

interface FormProps<Input> {
  onSubmit: (input: Input) => void;
  isPending: boolean;
  /** Why the last try failed. */
  error: Error | null;
}

interface SecretProps<Secret> {
  secret: Secret;
  onCopy: () => void;
  onDone: () => void;
}
