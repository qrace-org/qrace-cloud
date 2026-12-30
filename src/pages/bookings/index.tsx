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


import { useQuery, useSuspenseQuery } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { DateTime } from "luxon";
import { useState } from "react";
import { useParams } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { PageHeader } from "@/components/ui/page-header";
import { Sheet, SheetContent } from "@/components/ui/sheet";
import { type Booking, getBookingRulesQuery } from "@/lib/api/bookings";
import { getDeviceQuery, getDeviceStatus } from "@/lib/api/devices";
import { BookingSummary } from "./components/booking-summary";
import { BookingsCalendar } from "./components/bookings-calendar";
import { NewBookingForm } from "./components/new-booking-form";

/** Shows when a chip is booked, and books it. */
export function BookingsPage() {
  const { name = "" } = useParams();
  const { data: device } = useSuspenseQuery(getDeviceQuery(name));
  const status = getDeviceStatus(device);
  const isOnline = status === "online";
  const { data: rules, error } = useQuery({
    ...getBookingRulesQuery(name),
    enabled: isOnline,
  });
  const [isOpen, setIsOpen] = useState(false);
  const [booking, setBooking] = useState<Booking>();
  const [draft, setDraft] = useState<Draft>({});

  function openBooking(booking: Booking) {
    setBooking(booking);
    setIsOpen(true);
  }

  function openForm(draft: Draft) {
    setBooking(undefined);
    setDraft(draft);
    setIsOpen(true);
  }

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader
        title={`Bookings of ${name}`}
        description="While a chip is booked, it runs the jobs of one person."
      >
        {isOnline && rules && (
          <Button onClick={() => openForm({})}>
            <Plus className="mr-2 h-4 w-4" />
            New booking
          </Button>
        )}
      </PageHeader>
      {!isOnline && (
        <p>
          The chip is {status}. It keeps its bookings itself, so they can be
          seen and made only while it is online.
        </p>
      )}
      {isOnline && <ErrorText error={error} />}
      {isOnline && rules && (
        <>
          <p className="text-sm text-muted-foreground">
            All times are in your time zone, {formatZone()}.
          </p>
          <BookingsCalendar
            deviceName={name}
            rules={rules}
            onOpen={openBooking}
            onChoose={openForm}
          />
          <Sheet open={isOpen} onOpenChange={setIsOpen}>
            <SheetContent
              aria-describedby={undefined}
              className="overflow-y-auto sm:max-w-md"
            >
              {booking ? (
                <BookingSummary
                  deviceName={name}
                  booking={booking}
                  onCancelled={() => setIsOpen(false)}
                />
              ) : (
                <NewBookingForm
                  deviceName={name}
                  rules={rules}
                  onCreated={setBooking}
                  {...draft}
                />
              )}
            </SheetContent>
          </Sheet>
        </>
      )}
    </main>
  );
}

/** A time that was chosen on the calendar, if any was. */
interface Draft {
  start?: DateTime;
  minutes?: number;
}

/** Writes the time zone of the reader, as "Europe/Stockholm (UTC+1)". */
function formatZone(): string {
  const now = DateTime.now();
  return now.offset === 0
    ? now.zoneName!
    : `${now.zoneName} (UTC${now.toFormat("Z")})`;
}
