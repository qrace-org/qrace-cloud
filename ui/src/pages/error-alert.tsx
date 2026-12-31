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
import { useSignOut } from "@/hooks/use-sign-out";
import { isMissing, isSignedOut } from "@/lib/api/client";
import { NotFoundPage } from "./not-found";

/** Says in place of a page why it cannot be shown. Whoever is not signed in is sent to do so, and then comes back. */
export function ErrorAlert() {
  const error = useRouteError();
  const { pathname, search } = useLocation();
  const { mutate: signOut, error: signOutError } = useSignOut();

  if (isSignedOut(error)) {
    const query = new URLSearchParams({ return_to: pathname + search });
    return <Navigate to={`/login?${query}`} replace />;
  }

  if (isMissing(error)) {
    return <NotFoundPage />;
  }

  return (
    <main className="grid min-h-[60vh] place-items-center p-4">
      <Card className="w-full max-w-md" role="alert">
        <CardHeader>
          <CardTitle>Error</CardTitle>
        </CardHeader>
        <CardContent className="text-destructive">
          <p className="first-letter:uppercase">
            {error instanceof Error ? error.message : String(error)}
          </p>
          {signOutError && <p>Sign-out failed: {signOutError.message}</p>}
        </CardContent>
        <CardFooter className="gap-3">
          <Button onClick={() => window.location.reload()}>Retry</Button>
          <Button variant="outline" onClick={() => signOut()}>
            Sign out
          </Button>
        </CardFooter>
      </Card>
    </main>
  );
}
