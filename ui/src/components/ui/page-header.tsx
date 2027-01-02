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


import type { PropsWithChildren, ReactNode } from "react";

/** The title of a page, with the page's main button at the right. */
export function PageHeader({
  title,
  badge,
  children,
}: PropsWithChildren<Props>) {
  return (
    <header className="flex flex-wrap items-center justify-between gap-4">
      <div className="flex flex-wrap items-center gap-3">
        <h1 className="text-3xl font-semibold tracking-tight">{title}</h1>
        {badge}
      </div>
      {children}
    </header>
  );
}

interface Props {
  title: string;
  /** What is to be known of all that is on the page. */
  badge?: ReactNode;
}
