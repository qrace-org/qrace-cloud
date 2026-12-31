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

import { Fragment } from "react";
import { Link, useLocation } from "react-router-dom";
import {
  Breadcrumb,
  BreadcrumbItem,
  BreadcrumbLink,
  BreadcrumbList,
  BreadcrumbSeparator,
} from "@/components/ui/breadcrumb";
import { ADMIN_LINKS, NAV_LINKS } from "../nav-items";

const LINKS = [...NAV_LINKS, ...ADMIN_LINKS];
/** What the parts of an address are called that no menu leads to. */
const PARTS: Record<string, string> = {
  admin: "Administration",
  bookings: "Bookings",
  calibrations: "Calibrations",
  settings: "Settings",
};

const ID = /^([0-9a-f]{8})(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/;

/** Shows where one is, with a link to each page above. */
export function TopbarBreadcrumb() {
  const { pathname } = useLocation();
  const parts = pathname.split("/").filter(Boolean);
  const pages = parts.map((part, index) => {
    const address = `/${parts.slice(0, index + 1).join("/")}`;
    const link = LINKS.find(({ to }) => to === address);
    return { address, text: link?.text ?? PARTS[part] ?? formatId(part) };
  });

  return (
    <Breadcrumb className="hidden md:flex">
      <BreadcrumbList>
        <BreadcrumbItem>
          <BreadcrumbLink asChild>
            <Link to="/">Dashboard</Link>
          </BreadcrumbLink>
        </BreadcrumbItem>
        {pages.map(({ address, text }) => (
          <Fragment key={address}>
            <BreadcrumbSeparator />
            <BreadcrumbItem>
              <BreadcrumbLink asChild>
                <Link to={address}>{text}</Link>
              </BreadcrumbLink>
            </BreadcrumbItem>
          </Fragment>
        ))}
      </BreadcrumbList>
    </Breadcrumb>
  );
}

/** The first part of an id, which is enough to tell it from others. What is no id stays as it is. */
function formatId(part: string): string {
  return ID.exec(part)?.[1] ?? part;
}
