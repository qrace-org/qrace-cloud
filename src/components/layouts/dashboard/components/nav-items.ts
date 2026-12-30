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


import {
  Cpu,
  FolderOpen,
  Home,
  KeyRound,
  type LucideIcon,
  MailQuestion,
} from "lucide-react";

/** The pages in the menu, which the sidebar and the menu of a small screen both show. */
export const NAV_LINKS: NavLink[] = [
  { to: "/", text: "Home", Icon: Home },
  { to: "/devices", text: "Chips", Icon: Cpu },
  { to: "/projects", text: "Projects", Icon: FolderOpen },
  { to: "/requests", text: "My requests", Icon: MailQuestion },
  { to: "/tokens", text: "Tokens", Icon: KeyRound },
];

interface NavLink {
  to: string;
  text: string;
  Icon: LucideIcon;
}
