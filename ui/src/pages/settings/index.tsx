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


import { PageHeader } from "@/components/ui/page-header";
import { AccountCard } from "./components/account-card";
import { DataCard } from "./components/data-card";
import { NotificationsCard } from "./components/notifications-card";
import { PassphraseCard } from "./components/passphrase-card";

/** Shows which mail one gets, one's passphrase, what one can do with one's data, and one's account. */
export function SettingsPage() {
  return (
    <main className="grid max-w-3xl grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader title="Settings" />
      <NotificationsCard />
      <PassphraseCard />
      <DataCard />
      <AccountCard />
    </main>
  );
}
