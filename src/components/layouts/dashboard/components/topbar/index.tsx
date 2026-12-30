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


import { DarkToggleBtn } from "@/components/ui/dark-toggle-btn";
import { AccountMenu } from "./account-menu";
import { TopbarBreadcrumb } from "./breadcrumb";
import { MobileMenu } from "./mobile-menu";
import { NoticesBell } from "./notices-bell";
import { ProjectSelect } from "./project-select";

/** The bar above a page: where one is, which project one works in, and who one is. */
export function Topbar() {
  return (
    <header className="sticky top-0 z-30 flex h-[70px] items-center gap-3 border-b bg-background/85 px-4 backdrop-blur-xl sm:px-7">
      <MobileMenu />
      <TopbarBreadcrumb />
      <div className="ml-auto flex items-center gap-3">
        <DarkToggleBtn />
        <NoticesBell />
        <ProjectSelect />
        <AccountMenu />
      </div>
    </header>
  );
}
