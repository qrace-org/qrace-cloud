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


import { createRoutesFromElements, Navigate, Route } from "react-router-dom";
import { AdminOnly } from "./components/layouts/admin-only";
import { Dashboard } from "./components/layouts/dashboard";
import { AdminAnnouncementsPage } from "./pages/admin-announcements";
import { AdminCalibrationPage } from "./pages/admin-calibration";
import { AdminChipPage } from "./pages/admin-chip";
import { AdminChipsPage } from "./pages/admin-chips";
import { AdminProjectsPage } from "./pages/admin-projects";
import { AdminUsersPage } from "./pages/admin-users";
import { ApprovalsPage } from "./pages/approvals";
import { BookingsPage } from "./pages/bookings";
import { ChipDetailPage } from "./pages/chip-detail";
import { ChipsPage } from "./pages/chips";
import { DashboardPage } from "./pages/dashboard";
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
        <Route index element={<DashboardPage />} />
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
        <Route path="admin" element={<AdminOnly />}>
          <Route index element={<Navigate to="chips" replace />} />
          <Route path="chips" element={<AdminChipsPage />} />
          <Route path="chips/:name" element={<AdminChipPage />} />
          <Route
            path="chips/:name/calibrations"
            element={<Navigate to=".." relative="path" replace />}
          />
          <Route
            path="chips/:name/calibrations/:id"
            element={<AdminCalibrationPage />}
          />
          <Route path="projects" element={<AdminProjectsPage />} />
          <Route path="users" element={<AdminUsersPage />} />
          <Route path="announcements" element={<AdminAnnouncementsPage />} />
        </Route>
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
