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


import { Navigate, useLocation, useRouteError } from "react-router-dom";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { isSignedOut } from "@/lib/api/client";

/** Says in place of a page why it cannot be shown. Whoever is not signed in is sent to do so, and then comes back. */
export function ErrorAlert() {
  const error = useRouteError();
  const { pathname, search } = useLocation();

  if (isSignedOut(error)) {
    const query = new URLSearchParams({ return_to: pathname + search });
    return <Navigate to={`/login?${query}`} replace />;
  }

  return (
    <main className="grid min-h-[60vh] place-items-center p-4">
      <Card className="w-full max-w-md" role="alert">
        <CardHeader>
          <CardTitle>Something went wrong</CardTitle>
        </CardHeader>
        <CardContent className="text-destructive">
          {error instanceof Error ? error.message : String(error)}
        </CardContent>
        <CardFooter>
          <Button onClick={() => window.location.reload()}>Try again</Button>
        </CardFooter>
      </Card>
    </main>
  );
}
