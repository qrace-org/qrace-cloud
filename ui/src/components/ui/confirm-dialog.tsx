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
import { type ReactElement, type ReactNode, type RefObject, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { ErrorText } from "@/components/ui/error-text";

/** A button that asks before something that cannot be undone. */
export function ConfirmDialog(props: Props) {
  const [isOpen, setIsOpen] = useState(false);
  return <Question {...props} isOpen={isOpen} onOpenChange={setIsOpen} />;
}

/** The question alone, for what is not begun with a button. It stays open until that is done, and says why if it fails. */
export function Question({
  isOpen,
  onOpenChange,
  trigger,
  title,
  description,
  confirmText,
  cancelText = "Cancel",
  isDestructive,
  onConfirm,
  opener,
}: QuestionProps) {
  const { mutate, isPending, error, reset } = useMutation({
    mutationFn: onConfirm,
    // or it would wait without a word while one is offline
    networkMode: "always",
    onSuccess: () => onOpenChange(false),
  });

  function handleOpenChange(isOpen: boolean) {
    reset();
    onOpenChange(isOpen);
  }

  return (
    <Dialog open={isOpen} onOpenChange={handleOpenChange}>
      {trigger && <DialogTrigger asChild>{trigger}</DialogTrigger>}
      <DialogContent
        onCloseAutoFocus={(event) => {
          if (!opener?.current) return;
          event.preventDefault();
          opener.current.focus();
        }}
      >
        <DialogHeader>
          <DialogTitle className="leading-snug [overflow-wrap:anywhere]">
            {title}
          </DialogTitle>
          <DialogDescription>{description}</DialogDescription>
        </DialogHeader>
        <ErrorText error={error} />
        <DialogFooter className="gap-2">
          <DialogClose asChild>
            <Button variant="outline">{cancelText}</Button>
          </DialogClose>
          <Button
            variant={isDestructive ? "destructive" : "default"}
            disabled={isPending}
            onClick={() => mutate()}
          >
            {confirmText}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

interface Props {
  /** The button that asks. */
  trigger: ReactElement;
  /** The question, as "Delete this token?". */
  title: ReactNode;
  /** What happens, in one sentence. */
  description: ReactNode;
  /** What the button to do it says, as "Delete". */
  confirmText: string;
  /** What the button not to do it says, if "Cancel" could mean either. */
  cancelText?: string;
  /** Whether something is lost by it, which makes the button red. */
  isDestructive?: boolean;
  onConfirm: () => Promise<unknown>;
}

interface QuestionProps extends Omit<Props, "trigger"> {
  trigger?: ReactElement;
  /** What gets the focus back, if what one chose is gone by then, as the item of a menu is. */
  opener?: RefObject<HTMLElement | null>;
  isOpen: boolean;
  onOpenChange: (isOpen: boolean) => void;
}
