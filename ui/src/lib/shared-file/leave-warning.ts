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

const UNSAVED = new Set<object>();

/** Has the browser ask before the page is closed, as long as an editor has something that is not saved. */
export function setUnsaved(editor: object, isUnsaved: boolean) {
  if (isUnsaved) UNSAVED.add(editor);
  else UNSAVED.delete(editor);
  if (UNSAVED.size > 0) window.addEventListener("beforeunload", handleLeave);
  else window.removeEventListener("beforeunload", handleLeave);
}

function handleLeave(event: BeforeUnloadEvent) {
  event.preventDefault();
}
