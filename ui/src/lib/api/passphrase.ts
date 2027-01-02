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

import { queryOptions } from "@tanstack/react-query";
import { client } from "./client";

/** Whether one has a passphrase, and has given it in this browser. */
export const passphraseQuery = queryOptions({
  queryKey: ["passphrase"],
  queryFn: async () => (await client.GET("/me/passphrase")).data!,
});

/** Sets one's first passphrase, and gives the recovery code, which is in this answer and in no other. */
export async function setPassphrase(passphrase: string): Promise<string> {
  const { data } = await client.POST("/me/passphrase", {
    body: { passphrase },
  });
  return data!.recovery_code;
}

/** Gives one's passphrase in this browser, which then opens what is encrypted until one signs out. */
export async function sendPassphrase(passphrase: string) {
  await client.POST("/me/passphrase/unlock", { body: { passphrase } });
}

/** Changes one's passphrase. */
export async function updatePassphrase(current: string, passphrase: string) {
  await client.PUT("/me/passphrase", { body: { current, passphrase } });
}

/** Sets another passphrase with the recovery code, and gives the next code. */
export async function restorePassphrase(
  recovery_code: string,
  passphrase: string,
): Promise<string> {
  const { data } = await client.POST("/me/passphrase/recovery", {
    body: { recovery_code, passphrase },
  });
  return data!.recovery_code;
}

/** Gives another recovery code in place of the one before. */
export async function replaceRecoveryCode(passphrase: string): Promise<string> {
  const { data } = await client.POST("/me/passphrase/recovery-code", {
    body: { passphrase },
  });
  return data!.recovery_code;
}

/** Deletes one's passphrase, with the keys that it opens. */
export async function deletePassphrase() {
  await client.DELETE("/me/passphrase");
}
