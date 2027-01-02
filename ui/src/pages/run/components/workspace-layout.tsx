// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

import { type ReactNode, useEffect } from "react";
import {
  Group,
  Panel,
  useDefaultLayout,
  usePanelRef,
} from "react-resizable-panels";
import { useIsPhone } from "@/hooks/use-is-phone";
import { cn } from "@/lib/utils";
import { useRunPageStore } from "../run-page-state";
import { ResizeHandle } from "./resize-handle";

/** Puts the parts of the Run page beside each other, as wide as one drags them. On a phone they are below each other. */
export function WorkspaceLayout({ toolbar, side, editor, panel }: Props) {
  const isPhone = useIsPhone();
  const {
    isSideShown,
    splitView,
    isPanelShown,
    isPanelRight,
    isPanelFull,
    setIsPanelFull,
  } = useRunPageStore();
  const editorRef = usePanelRef();
  const columns = useDefaultLayout({
    id: "run-columns",
    panelIds: isSideShown ? ["side", "work"] : ["work"],
  });
  const work = useDefaultLayout({
    id: "run-work",
    panelIds: isPanelShown ? ["editor", "panel"] : ["editor"],
  });

  useEffect(() => {
    if (isPanelFull) editorRef.current?.collapse();
    else editorRef.current?.expand();
  }, [isPanelFull, editorRef]);

  if (isPhone) {
    return (
      <div className="grid grid-cols-1 gap-4">
        {toolbar}
        {isSideShown && <Frame>{side}</Frame>}
        <Frame className={splitView ? "h-[100dvh]" : "h-[60dvh]"}>
          {editor}
        </Frame>
        {isPanelShown && <Frame>{panel}</Frame>}
      </div>
    );
  }
  return (
    // as high as what the bar at the top leaves of the window
    <div className="flex h-[calc(100dvh-102px)] min-h-[30rem] flex-col gap-3">
      {toolbar}
      <Frame className="min-h-0 grow">
        <Group {...columns} orientation="horizontal">
          {isSideShown && (
            <>
              <Panel id="side" defaultSize="18%" minSize="180px" maxSize="40%">
                {side}
              </Panel>
              <ResizeHandle label="Resize files" />
            </>
          )}
          <Panel id="work" minSize="40%">
            <Group
              {...work}
              orientation={isPanelRight ? "horizontal" : "vertical"}
            >
              <Panel
                id="editor"
                minSize="15%"
                panelRef={editorRef}
                collapsible
                // it can be dragged shut as well
                onResize={({ asPercentage }) =>
                  setIsPanelFull(asPercentage === 0)
                }
              >
                {editor}
              </Panel>
              {isPanelShown && (
                <>
                  <ResizeHandle label="Resize panel" />
                  <Panel id="panel" defaultSize="45%" minSize="15%">
                    {panel}
                  </Panel>
                </>
              )}
            </Group>
          </Panel>
        </Group>
      </Frame>
    </div>
  );
}

interface Props {
  toolbar: ReactNode;
  side: ReactNode;
  editor: ReactNode;
  panel: ReactNode;
}

function Frame({ className, children }: FrameProps) {
  return (
    <div className={cn("overflow-hidden rounded-md border bg-card", className)}>
      {children}
    </div>
  );
}

interface FrameProps {
  className?: string;
  children: ReactNode;
}
