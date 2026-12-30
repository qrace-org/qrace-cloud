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
import { useEffect } from "react";
import { useSearchParams } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { DarkToggleBtn } from "@/components/ui/dark-toggle-btn";
import { Logo } from "@/components/ui/logo";
import { makeLoginAddress, providersQuery } from "@/lib/api/auth";
import { useAppStore } from "@/lib/app-state";

/** Shows the ways to sign in. One comes back to the page in `return_to` of the address, or else to the first. */
export function LoginPage() {
  const { data: providers } = useSuspenseQuery(providersQuery);
  const [query] = useSearchParams();
  const returnTo = query.get("return_to") ?? "/";
  const forgetProject = useAppStore((state) => state.forgetProject);

  // the next person to sign in here may be another one, and is not to spend its time
  useEffect(forgetProject, [forgetProject]);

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
          {providers.length === 0 && (
            <p className="text-muted-foreground">
              There is no way to sign in yet. Whoever runs this cloud has to add
              one to its configuration.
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
      </section>
    </main>
  );
}

/** Says beside the sign-in what a cloud is, where there is room. */
function Welcome() {
  return (
    <section className="relative hidden overflow-hidden bg-sidebar p-12 text-sidebar-highlight lg:flex lg:flex-col xl:p-16">
      <img
        src="/logo.svg"
        alt=""
        className="absolute -bottom-32 -right-32 w-[36rem] opacity-10"
      />
      <Logo />
      <div className="relative my-auto max-w-xl">
        <p className="mb-6 text-sm font-semibold text-sidebar-signal">qrace-cloud</p>
        <p className="font-display text-5xl font-semibold leading-[1.08] tracking-tight xl:text-6xl">
          Many chips behind one interface.
        </p>
        <p className="mt-6 max-w-lg leading-relaxed text-sidebar-soft">
          Send a circuit to any of them, and follow it from the queue to its
          result.
        </p>
      </div>
    </section>
  );
}
