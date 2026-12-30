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


import { useSyncExternalStore } from "react";

const QUERY = "(max-width: 639px)";

/** Tells whether the window is as narrow as a phone's, also after it is turned or made wider. */
export function useIsPhone(): boolean {
  return useSyncExternalStore(watchWidth, () => matchMedia(QUERY).matches);
}

function watchWidth(onChange: () => void) {
  const query = matchMedia(QUERY);
  query.addEventListener("change", onChange);
  return () => query.removeEventListener("change", onChange);
}
