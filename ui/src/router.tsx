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


import { createRoutesFromElements, Route } from "react-router-dom";
import { Dashboard } from "./components/layouts/dashboard";
import { ApprovalsPage } from "./pages/approvals";
import { BookingsPage } from "./pages/bookings";
import { ChipDetailPage } from "./pages/chip-detail";
import { ChipsPage } from "./pages/chips";
import { CloudPage } from "./pages/cloud";
import { ErrorAlert } from "./pages/error-alert";
import { JoinPage } from "./pages/join";
import { LoginPage } from "./pages/login";
import { NotFoundPage } from "./pages/not-found";
import { PrivacyPage } from "./pages/privacy";
import { ProjectsPage } from "./pages/projects";
import { RequestsPage } from "./pages/requests";
import { RunPage } from "./pages/run";
import { SettingsPage } from "./pages/settings";
import { TokensPage } from "./pages/tokens";

export const routes = createRoutesFromElements(
  <>
    <Route element={<Dashboard />} errorElement={<ErrorAlert />}>
      <Route errorElement={<ErrorAlert />}>
        <Route index element={<CloudPage />} />
        <Route path="chips" element={<ChipsPage />} />
        <Route path="chips/:name" element={<ChipDetailPage />} />
        <Route path="chips/:name/bookings" element={<BookingsPage />} />
        <Route path="run" element={<RunPage />} />
        <Route path="projects" element={<ProjectsPage />} />
        <Route path="requests" element={<RequestsPage />} />
        <Route path="approvals" element={<ApprovalsPage />} />
        <Route path="join/:projectId" element={<JoinPage />} />
        <Route path="settings" element={<SettingsPage />} />
        <Route path="tokens" element={<TokensPage />} />
        <Route path="*" element={<NotFoundPage />} />
      </Route>
    </Route>
    <Route
      path="privacy"
      element={<PrivacyPage />}
      errorElement={<ErrorAlert />}
    />
    <Route
      path="login"
      element={<LoginPage />}
      errorElement={<ErrorAlert />}
    />
  </>,
);
