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

// Puts a menu of the versions that docs/publish.sh has published into the sidebar. A version is a folder of the site,
// beside versions.json. A book that is only built or served on one's own computer has no such file, and gets no menu.

const versionRoot = new URL(path_to_root || './', window.location.href);

addVersionMenu();

/** Adds the menu, if the site has versions. */
async function addVersionMenu() {
  const versions = await readVersions();
  const sidebar = document.querySelector('#mdbook-sidebar, #sidebar');
  if (versions.length === 0 || !sidebar) {
    return;
  }
  const menu = document.createElement('select');
  menu.setAttribute('aria-label', 'Version of the documentation');
  for (const version of versions) {
    menu.add(new Option(version === 'dev' ? 'dev (not released)' : version, version));
  }
  menu.value = readVersion();
  menu.addEventListener('change', () => openVersion(menu.value));

  const label = document.createElement('label');
  label.className = 'version-menu';
  label.append('Version ', menu);
  sidebar.prepend(label);
}

/** The names of the versions, newest first, or none. */
async function readVersions() {
  try {
    const answer = await fetch(new URL('../versions.json', versionRoot));
    return answer.ok ? await answer.json() : [];
  } catch {
    return [];
  }
}

/** The version that is being read: the name of the folder that the book is in. */
function readVersion() {
  return versionRoot.pathname.split('/').at(-2);
}

/** Goes to the same page of another version, or to its first page if it has no such one. */
async function openVersion(version) {
  const otherRoot = new URL(`../${version}/`, versionRoot);
  const samePage = new URL(window.location.pathname.slice(versionRoot.pathname.length), otherRoot);
  const answer = await fetch(samePage, { method: 'HEAD' }).catch(() => null);
  window.location.href = answer?.ok ? samePage.href + window.location.hash : otherRoot.href;
}
