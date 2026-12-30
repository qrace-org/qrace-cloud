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


import { useSuspenseQuery } from "@tanstack/react-query";
import { ArrowRight } from "lucide-react";
import { useSearchParams } from "react-router-dom";
import { Footer } from "@/components/layouts/footer";
import { Button } from "@/components/ui/button";
import { DarkToggleBtn } from "@/components/ui/dark-toggle-btn";
import { ErrorText } from "@/components/ui/error-text";
import { Logo } from "@/components/ui/logo";
import { makeLoginAddress, providersQuery } from "@/lib/api/auth";

/** What a sign-in that failed says, by the code that the cloud puts in the address. */
const ERRORS: Record<string, Error> = {
  "given-up": new Error("Sign-in cancelled"),
  expired: new Error("Sign-in expired"),
  "other-way": new Error("This email signs in another way"),
  "not-allowed": new Error("Access denied"),
  "provider-failed": new Error("Sign-in not available"),
};

/** Shows the ways to sign in, and why the last try failed. One comes back to the page in `return_to` of the address, or else to the first. */
export function LoginPage() {
  const { data: providers } = useSuspenseQuery(providersQuery);
  const [query] = useSearchParams();
  const returnTo = query.get("return_to") ?? "/";
  const error = ERRORS[query.get("error") ?? ""] ?? null;

  return (
    <main className="grid min-h-screen bg-background lg:grid-cols-[1.08fr_0.92fr]">
      <Welcome />
      <section className="flex min-h-screen flex-col px-6 py-6 sm:px-12 lg:px-16 xl:px-24">
        <div className="flex items-center justify-between lg:justify-end">
          <Logo className="lg:hidden" />
          <DarkToggleBtn />
        </div>
        <div className="my-auto grid w-full max-w-md gap-4 self-center py-16">
          <h1 className="text-4xl font-semibold tracking-tight">Sign in</h1>
          <ErrorText error={error} />
          {providers.length === 0 && (
            <p className="text-muted-foreground">
              No sign-in methods configured
            </p>
          )}
          {providers.map(({ name, title }) => (
            <Button key={name} size="lg" asChild className="justify-between">
              <a href={makeLoginAddress(name, returnTo)}>
                Continue with {title}
                <ArrowRight className="h-4 w-4" />
              </a>
            </Button>
          ))}
        </div>
        <div className="-mx-4 sm:-mx-7">
          <Footer />
        </div>
      </section>
    </main>
  );
}

/** Shows the name beside the sign-in, where there is room. */
function Welcome() {
  return (
    <section className="relative hidden overflow-hidden bg-sidebar p-12 text-sidebar-highlight lg:flex lg:flex-col xl:p-16">
      <img
        src="/logo.svg"
        alt=""
        className="absolute -bottom-32 -right-32 w-[36rem] opacity-10"
      />
      <Logo />
      <p className="relative my-auto max-w-xl font-display text-5xl font-semibold leading-[1.08] tracking-tight xl:text-6xl">
        Many chips behind one interface
      </p>
    </section>
  );
}
