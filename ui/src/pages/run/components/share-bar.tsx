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

/** Draws a part of a whole, from 0 to 1, as a bar with its percentage. */
export function ShareBar({ share }: Props) {
  const percent = `${(share * 100).toFixed(1)}%`;
  return (
    <div className="flex items-center gap-3">
      <div className="h-3 flex-1 rounded-sm bg-muted">
        <div
          className="h-full rounded-sm bg-primary"
          style={{ width: percent }}
        />
      </div>
      <span className="w-12 text-right tabular-nums">{percent}</span>
    </div>
  );
}

interface Props {
  share: number;
}
