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
import { logOut } from "@/lib/api/auth";

/** Signs one out, and goes to the sign-in. If it fails, its `error` says why. */
export function useSignOut() {
  return useMutation({
    mutationFn: logOut,
    // a page that is loaded anew has forgotten all that it knew of the person
    onSuccess: () => window.location.assign("/login"),
  });
}
