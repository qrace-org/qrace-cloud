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

/** Has the browser keep what is at an address as a file. */
export function saveAddress(address: string, name: string) {
  const link = document.createElement("a");
  link.href = address;
  link.download = name;
  link.click();
}

/** Has the browser keep a text as a file. */
export function saveText(text: string, name: string) {
  const address = URL.createObjectURL(new Blob([text]));
  saveAddress(address, name);
  URL.revokeObjectURL(address);
}
