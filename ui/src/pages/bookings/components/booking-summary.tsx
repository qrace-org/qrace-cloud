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


import { useQueryClient, useSuspenseQuery } from "@tanstack/react-query";
import { DateTime } from "luxon";
import { ProjectName } from "@/components/project-name";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { DetailItem } from "@/components/ui/detail-item";
import { SheetTitle } from "@/components/ui/sheet";
import { StatusBadge } from "@/components/ui/status-badge";
import { meQuery } from "@/lib/api/auth";
import {
  type Booking,
  cancelBooking,
  getBookingsKey,
  isForCalibration,
} from "@/lib/api/bookings";
import { formatDateTime } from "@/lib/time";
import { useBookers } from "@/hooks/use-bookers";
import { formatTaskTypes } from "./task-types";

/** Shows a booking in the panel at the side, where the one who made it or an administrator can cancel it. Once it
 * has begun, only an administrator can, and only one for calibration. */
export function BookingSummary({ deviceName, booking, onCancelled }: Props) {
  const queryClient = useQueryClient();
  const { data: me } = useSuspenseQuery(meQuery);
  const findBooker = useBookers();
  const { user, project } = findBooker(booking);
  const isMine = booking.user_id === me.id;
  const now = DateTime.now();
  const hasBegun = DateTime.fromISO(booking.starts_at) <= now;
  const isOver = DateTime.fromISO(booking.ends_at) <= now;
  const isCalibration = isForCalibration(booking);
  const isCancellable = hasBegun
    ? me.is_admin && isCalibration && !isOver
    : isMine || me.is_admin;

  async function handleCancel() {
    try {
      await cancelBooking(deviceName, booking.id);
    } finally {
      // it may be cancelled already, so also if it fails
      await queryClient.invalidateQueries({
        queryKey: getBookingsKey(deviceName),
      });
    }
    onCancelled();
  }

  return (
    <div className="grid gap-6">
      <SheetTitle className="pr-6">Booking</SheetTitle>
      <dl className="grid gap-3 text-sm">
        {isCalibration && (
          <>
            <DetailItem label="Status">
              <StatusBadge status={booking.status} />
            </DetailItem>
            <DetailItem label="Type">
              {formatTaskTypes(booking.task_types)}
            </DetailItem>
          </>
        )}
        {user && (
          <DetailItem label="User">
            <span className="[overflow-wrap:anywhere]">{user}</span>
          </DetailItem>
        )}
        {booking.scope === "project" && (
          <DetailItem label="Project">
            <span className="[overflow-wrap:anywhere]">
              {project ? <ProjectName project={project} /> : "Private"}
            </span>
          </DetailItem>
        )}
        <DetailItem label="Start">{formatDateTime(booking.starts_at)}</DetailItem>
        <DetailItem label="End">{formatDateTime(booking.ends_at)}</DetailItem>
      </dl>
      {isCancellable && (
        <ConfirmDialog
          trigger={
            <Button variant="destructive-outline" className="w-fit">
              Cancel booking
            </Button>
          }
          title="Cancel booking?"
          description="Others can book this time."
          confirmText="Cancel booking"
          isDestructive
          cancelText="Keep"
          onConfirm={handleCancel}
        />
      )}
    </div>
  );
}

interface Props {
  deviceName: string;
  booking: Booking;
  onCancelled: () => void;
}
