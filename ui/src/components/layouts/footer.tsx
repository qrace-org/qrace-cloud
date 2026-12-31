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


import { useQuery } from "@tanstack/react-query";
import { Link } from "react-router-dom";
import { privacyQuery } from "@/lib/api/privacy";

/** The line below every page, with the privacy policy, which is the operator's own if they have one. */
export function Footer() {
  const { data } = useQuery(privacyQuery);

  return (
    <footer className="px-4 py-4 text-xs text-muted-foreground sm:px-7">
      <Link
        to={data?.policy_url ?? "/privacy"}
        className="underline-offset-4 hover:text-foreground hover:underline"
      >
        Privacy policy
      </Link>
    </footer>
  );
}
