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


import { queryOptions } from "@tanstack/react-query";
import { client } from "./client";
import type { components } from "./schema";

/** What the privacy policy needs that depends on the cloud. */
export type PrivacyInfo = components["schemas"]["PrivacyInfo"];

/** What the operator says about privacy, and how long the cloud keeps things. Nobody has to sign in for it. */
export const privacyQuery = queryOptions({
  queryKey: ["privacy"],
  queryFn: async () => (await client.GET("/privacy")).data!,
});
