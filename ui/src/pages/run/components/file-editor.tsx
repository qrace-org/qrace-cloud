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

import type { Text } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { useQuery } from "@tanstack/react-query";
import { useMemo, useRef, useState } from "react";
import { ErrorText } from "@/components/ui/error-text";
import { QasmEditor, type QasmError } from "@/components/ui/qasm-editor";
import { type Device, getFrames } from "@/lib/api/devices";
import { type FileAddress, getFile, type OpenFile } from "@/lib/api/files";
import { FaultyCircuitError } from "@/lib/api/jobs";
import { type SaveState, connectContent } from "@/lib/shared-file/content";
import { connectCursors } from "@/lib/shared-file/cursors";

/** The editor of a file, which saves itself and shows what others write. The file is asked for once it is shown. */
export function FileEditor({ isShown, ...props }: Props) {
  const [wasShown, setWasShown] = useState(isShown);
  const { address } = props;
  const { data: file, error } = useQuery({
    queryKey: ["open-file", address.fileId],
    queryFn: () => getFile(address),
    enabled: wasShown || isShown,
    // from here on, the editor knows better
    staleTime: Infinity,
    gcTime: 0,
  });
  if (isShown && !wasShown) setWasShown(true);
  if (!file) {
    return (
      <div className="p-3">
        <ErrorText error={error} />
      </div>
    );
  }

  return <LoadedEditor {...props} file={file} />;
}

interface Props extends EditorProps {
  /** Whether it is the one in front. */
  isShown: boolean;
}

interface EditorProps {
  address: FileAddress;
  path: string;
  chip?: Device;
  onView: (view: EditorView | null) => void;
  /** Gets what is in the file, at first and after each change, also one of somebody else. */
  onText: (doc: Text) => void;
  onState: (state: SaveState) => void;
  onRun: () => void;
  onSave: () => void;
  /** Why the file did not run. */
  failure: Error | null;
}

function LoadedEditor({
  address,
  path,
  chip,
  onView,
  onText,
  onState,
  onRun,
  onSave,
  failure,
  file,
}: EditorProps & { file: OpenFile }) {
  const onStateRef = useRef(onState);
  onStateRef.current = onState;
  const onTextRef = useRef(onText);
  onTextRef.current = onText;
  const errors = useMemo(() => findErrors(failure), [failure]);
  const frames = useMemo(() => (chip ? getFrames(chip) : []), [chip]);
  const [extension] = useState(() => [
    connectContent(address, file, (state) => onStateRef.current(state)),
    connectCursors(address),
    EditorView.updateListener.of(
      ({ docChanged, state }) => docChanged && onTextRef.current(state.doc),
    ),
  ]);

  return (
    <QasmEditor
      initialValue={file.content}
      extension={extension}
      onView={(view) => {
        onView(view);
        if (view) onText(view.state.doc);
      }}
      onRun={onRun}
      onSave={onSave}
      numberOfQubits={chip?.number_of_qubits}
      frames={frames}
      errors={errors}
      label={path}
      className="h-full"
    />
  );
}

/** Finds what the editor marks. It counts columns from 1, and the cloud from 0. */
function findErrors(error: Error | null): QasmError[] {
  if (!(error instanceof FaultyCircuitError)) return [];
  return error.faults.map(({ message, line, column }) => ({
    message,
    line,
    column: (column ?? 0) + 1,
  }));
}
