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
import { CloudPage } from "./pages/cloud";
import { DeviceDetailPage } from "./pages/device-detail";
import { DevicesPage } from "./pages/devices";
import { ErrorAlert } from "./pages/error-alert";
import { LoginPage } from "./pages/login";
import { NotFoundPage } from "./pages/not-found";
import { ProjectsPage } from "./pages/projects";
import { RequestsPage } from "./pages/requests";
import { TokensPage } from "./pages/tokens";

export const routes = createRoutesFromElements(
  <>
    <Route element={<Dashboard />} errorElement={<ErrorAlert />}>
      <Route errorElement={<ErrorAlert />}>
        <Route index element={<CloudPage />} />
        <Route path="devices" element={<DevicesPage />} />
        <Route path="devices/:name" element={<DeviceDetailPage />} />
        <Route path="devices/:name/bookings" element={<BookingsPage />} />
        <Route path="projects" element={<ProjectsPage />} />
        <Route path="requests" element={<RequestsPage />} />
        <Route path="approvals" element={<ApprovalsPage />} />
        <Route path="tokens" element={<TokensPage />} />
        <Route path="*" element={<NotFoundPage />} />
      </Route>
    </Route>
    <Route
      path="login"
      element={<LoginPage />}
      errorElement={<ErrorAlert />}
    />
  </>,
);
