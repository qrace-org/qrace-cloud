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


import {
  useMutation,
  useQueryClient,
  useSuspenseQuery,
} from "@tanstack/react-query";
import {
  Card,
  CardContent,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { ErrorText } from "@/components/ui/error-text";
import { Switch } from "@/components/ui/switch";
import {
  type NoticeKind,
  mailQuery,
  refuseMail,
} from "@/lib/api/notices";
import { NOTICE_KINDS } from "@/lib/notice-kinds";

// that one's account is to be deleted is mailed in any case
const KINDS = (Object.keys(NOTICE_KINDS) as NoticeKind[]).filter(
  (kind) => kind !== "account",
);

/** Chooses which notifications come by mail too, if the cloud sends mail. */
export function NotificationsCard() {
  const queryClient = useQueryClient();
  const { data: mail } = useSuspenseQuery(mailQuery);
  const { refused } = mail;
  const { mutate, error } = useMutation({
    mutationFn: refuseMail,
    // one after the other, as each sends the whole choice
    scope: { id: "mail" },
    onMutate: (refused: NoticeKind[]) => {
      queryClient.setQueryData(mailQuery.queryKey, { ...mail, refused });
    },
    onError: () => queryClient.invalidateQueries(mailQuery),
  });

  function handleChange(kind: NoticeKind, isMailed: boolean) {
    const others = refused.filter((other) => other !== kind);
    mutate(isMailed ? others : [...others, kind]);
  }

  if (!mail.is_sent) return null;
  return (
    <Card>
      <CardHeader className="flex-row items-center justify-between space-y-0">
        <CardTitle>Notifications</CardTitle>
        <span className="text-sm text-muted-foreground">Email</span>
      </CardHeader>
      <CardContent className="grid gap-4">
        <ul className="grid gap-4 text-sm">
          {KINDS.map((kind) => {
            const { Icon, text } = NOTICE_KINDS[kind];
            return (
              <li key={kind} className="flex items-center gap-3">
                <Icon className="h-4 w-4 text-muted-foreground" aria-hidden />
                <span className="grow">{text}</span>
                <Switch
                  aria-label={`Email: ${text}`}
                  checked={!refused.includes(kind)}
                  onCheckedChange={(isMailed) => handleChange(kind, isMailed)}
                />
              </li>
            );
          })}
        </ul>
        <ErrorText error={error} />
      </CardContent>
    </Card>
  );
}
