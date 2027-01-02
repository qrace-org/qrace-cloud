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

import {
  ChevronDown,
  ChevronRight,
  Ellipsis,
  FileCode2,
  type LucideIcon,
} from "lucide-react";
import { type ReactNode, useState } from "react";
import { IconButton } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import type { ProjectFile } from "@/lib/api/files";
import { type Folder, getName } from "@/lib/paths";
import { cn } from "@/lib/utils";

/** A file, or a folder if it has no `fileId`. */
export interface Entry {
  path: string;
  fileId?: string;
}

/** Folders that fold, and files that open, each with a menu. */
export function FileTree({ tree, ...actions }: Props) {
  return (
    <ul>
      {tree.folders.map((folder) => (
        <FolderItem key={folder.path} folder={folder} {...actions} />
      ))}
      {tree.files.map(({ id, path }) => (
        <li key={id}>
          <Row
            Icon={FileCode2}
            name={getName(path)}
            isActive={id === actions.activeId}
            onClick={() => actions.onOpen(id)}
            menu={<EntryMenu entry={{ path, fileId: id }} {...actions} />}
          />
        </li>
      ))}
    </ul>
  );
}

interface Actions {
  activeId?: string;
  onOpen: (fileId: string) => void;
  /** Called with the folder that a new file is to be in. */
  onNew: (folder: string) => void;
  onRename: (entry: Entry) => void;
  onDownload: (entry: Entry) => void;
  onDelete: (entry: Entry) => void;
}

interface Props extends Actions {
  tree: Folder<ProjectFile>;
}

function FolderItem({ folder, ...actions }: FolderProps) {
  const [isOpen, setIsOpen] = useState(true);
  return (
    <li>
      <Row
        Icon={isOpen ? ChevronDown : ChevronRight}
        name={folder.name}
        isExpanded={isOpen}
        onClick={() => setIsOpen(!isOpen)}
        menu={<EntryMenu entry={{ path: folder.path }} {...actions} />}
      />
      {isOpen && (
        <div className="ml-4 border-l">
          <FileTree tree={folder} {...actions} />
        </div>
      )}
    </li>
  );
}

interface FolderProps extends Actions {
  folder: Folder<ProjectFile>;
}

function Row({ Icon, name, isActive, isExpanded, onClick, menu }: RowProps) {
  return (
    <div
      className={cn(
        "group flex items-center pr-1 hover:bg-muted",
        isActive && "bg-accent text-accent-foreground",
      )}
    >
      <button
        type="button"
        aria-current={isActive}
        aria-expanded={isExpanded}
        title={name}
        className="flex min-w-0 grow items-center gap-2 py-1 pl-3 text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
        onClick={onClick}
      >
        <Icon className="h-4 w-4 shrink-0 text-muted-foreground" aria-hidden />
        <span className="truncate">{name}</span>
      </button>
      {menu}
    </div>
  );
}

interface RowProps {
  Icon: LucideIcon;
  name: string;
  isActive?: boolean;
  /** Whether what is in a folder is shown. */
  isExpanded?: boolean;
  onClick: () => void;
  menu: ReactNode;
}

function EntryMenu({
  entry,
  onNew,
  onRename,
  onDownload,
  onDelete,
}: MenuProps) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <IconButton
          variant="ghost"
          // a screen that is touched has no pointer to hover with
          className="h-6 w-6 shrink-0 focus-visible:opacity-100 group-hover:opacity-100 data-[state=open]:opacity-100 sm:opacity-0"
          Icon={Ellipsis}
          tooltip="More"
          aria-label={`More: ${entry.path}`}
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        {!entry.fileId && (
          <DropdownMenuItem onSelect={() => onNew(entry.path)}>
            New file
          </DropdownMenuItem>
        )}
        <DropdownMenuItem onSelect={() => onRename(entry)}>
          Rename
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => onDownload(entry)}>
          Download
        </DropdownMenuItem>
        <DropdownMenuItem
          className="text-destructive focus:text-destructive"
          onSelect={() => onDelete(entry)}
        >
          Delete
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

interface MenuProps extends Omit<Actions, "activeId" | "onOpen"> {
  entry: Entry;
}
