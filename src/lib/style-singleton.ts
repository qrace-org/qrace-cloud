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


import { useEffect } from "react";

/**
 * Takes the place of the package `react-style-singleton`, with which Radix keeps a page still behind a dialog or a menu.
 *
 * The package adds a `<style>`, which the cloud's Content-Security-Policy refuses. A style sheet that a script makes is allowed.
 *
 * @returns a component that gives the page its `styles` while it is shown, once however often it is
 */
function makeStyle() {
  let sheet: CSSStyleSheet | undefined;
  let count = 0;

  return function Style({ styles }: { styles: string }) {
    useEffect(() => {
      count += 1;
      if (!sheet) {
        sheet = new CSSStyleSheet();
        sheet.replaceSync(styles);
        document.adoptedStyleSheets.push(sheet);
      }
      return () => {
        count -= 1;
        if (count > 0) return;
        document.adoptedStyleSheets = document.adoptedStyleSheets.filter(
          (adopted) => adopted !== sheet,
        );
        sheet = undefined;
      };
    }, [styles]);
    return null;
  };
}

export { makeStyle as styleSingleton };
