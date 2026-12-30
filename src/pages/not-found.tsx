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


import { Link, useLocation } from "react-router-dom";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";

/** Says that there is no page at an address. */
export function NotFoundPage() {
  const { pathname } = useLocation();

  return (
    <main className="grid min-h-[60vh] place-items-center p-4">
      <Card className="w-full max-w-md">
        <CardHeader>
          <CardTitle>There is no such page</CardTitle>
        </CardHeader>
        <CardContent className="break-words">
          Nothing is at {pathname}.
        </CardContent>
        <CardFooter>
          <Button asChild>
            <Link to="/">Go home</Link>
          </Button>
        </CardFooter>
      </Card>
    </main>
  );
}
