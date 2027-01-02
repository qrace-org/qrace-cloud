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

import { infiniteQueryOptions, queryOptions } from "@tanstack/react-query";
import { client } from "./client";
import type { components } from "./schema";
import { findNextSkip, LIMIT } from "./whole-list";

type Schemas = components["schemas"];
export type ProjectFile = Schemas["File"];
export type FileList = Schemas["FileList"];
export type OpenFile = Schemas["OpenFile"];
export type FileVersion = Schemas["FileVersion"];
export type OpenFileVersion = Schemas["OpenFileVersion"];
export type FileChange = Schemas["FileChange"];
export type Selection = Schemas["Selection"];

export const FILE_ENDING = ".qasm";
/** What the name of a git repository in one file ends in. */
export const BUNDLE_ENDING = ".bundle";

/** Where a file is: its project, and its own id. */
export interface FileAddress {
  projectId: string;
  fileId: string;
}

/** The files of a project by path, and how much room they take. */
export function getFilesQuery(projectId: string) {
  return queryOptions({
    queryKey: ["files", projectId],
    queryFn: async () => {
      const { data } = await client.GET("/projects/{id}/files", {
        params: { path: { id: projectId } },
      });
      return data!;
    },
  });
}

/** Gets a file with its content, and up to where it has the changes of an open page that names itself. */
export async function getFile(
  address: FileAddress,
  clientId?: string,
): Promise<OpenFile> {
  const { data } = await client.GET("/projects/{id}/files/{file_id}", {
    params: { path: makePath(address), query: { client_id: clientId } },
  });
  return data!;
}

/** What is in a file, to read only. It is asked for again once the cloud tells of a change. */
export function getContentQuery(address: FileAddress) {
  return queryOptions({
    queryKey: ["file-content", address.fileId],
    queryFn: async () => (await getFile(address)).content,
    staleTime: Infinity,
    // it may be of an encrypted project
    gcTime: 60_000,
  });
}

/** The address of a folder as a `.zip`, or of all files of a project. */
export function getArchiveAddress(projectId: string, folder = ""): string {
  const query = folder && `?folder=${encodeURIComponent(folder)}`;
  return `/api/v1/projects/${projectId}/files/archive${query}`;
}

/** The address of all files of a project with their versions, as a git repository in one file. */
export function getBundleAddress(projectId: string): string {
  return `/api/v1/projects/${projectId}/files/bundle`;
}

/** Keeps the circuits of a git repository with their history, but for those that it says are refused. */
export async function addBundle(
  projectId: string,
  bundle: Blob,
): Promise<Schemas["BundleFiles"]> {
  const { data } = await client.POST("/projects/{id}/files/bundle", {
    params: { path: { id: projectId } },
    headers: { "Content-Type": "application/octet-stream" },
    // the types take bytes for a list of numbers
    body: bundle as never,
    bodySerializer: (body) => body,
  });
  return data!;
}

/** Keeps a new file. One with something in it has to be OpenQASM 3. */
export async function createFile(
  projectId: string,
  path: string,
  content = "",
): Promise<ProjectFile> {
  const { data } = await client.POST("/projects/{id}/files", {
    params: { path: { id: projectId } },
    body: { path, content },
  });
  return data!;
}

/** Gives a file another path, which may be in another folder. */
export async function renameFile(address: FileAddress, path: string) {
  await client.PATCH("/projects/{id}/files/{file_id}", {
    params: { path: makePath(address) },
    body: { path },
  });
}

/** Deletes a file with its versions. */
export async function deleteFile(address: FileAddress) {
  await client.DELETE("/projects/{id}/files/{file_id}", {
    params: { path: makePath(address) },
  });
}

/** Gives a folder another path, and with it all files in it. */
export async function renameFolder(
  projectId: string,
  path: string,
  newPath: string,
) {
  await client.PATCH("/projects/{id}/files", {
    params: { path: { id: projectId } },
    body: { folder: path, path: newPath },
  });
}

/** Deletes all files in a folder, and in those within it. */
export async function deleteFolder(projectId: string, folder: string) {
  await client.DELETE("/projects/{id}/files", {
    params: { path: { id: projectId }, query: { folder } },
  });
}

/** Gets what others changed in a file after a revision, in order. */
export async function getChanges(
  address: FileAddress,
  since: number,
): Promise<FileChange[]> {
  const { data } = await client.GET("/projects/{id}/files/{file_id}/changes", {
    params: { path: makePath(address), query: { since } },
  });
  return data!;
}

/**
 * Changes a file.
 *
 * @param revision - the one that the changes were made to
 * @param changes - each as the JSON of a CodeMirror `ChangeSet`
 * @throws CloudError with the status 409 if others have changed it since
 */
export async function sendChanges(
  address: FileAddress,
  clientId: string,
  revision: number,
  changes: unknown[],
) {
  await client.POST("/projects/{id}/files/{file_id}/changes", {
    params: { path: makePath(address) },
    body: { client_id: clientId, revision, changes: changes as never },
  });
}

/** Tells the others who look at a file where one's cursor is, or that one has closed it. */
export async function sendCursor(
  address: FileAddress,
  clientId: string,
  selection?: Selection,
) {
  await client.POST("/projects/{id}/files/{file_id}/cursor", {
    params: { path: makePath(address) },
    body: { client_id: clientId, selection },
  });
}

/** The versions of a file, the newest first, as far as they have been asked for. */
export function getVersionsQuery(address: FileAddress) {
  return infiniteQueryOptions({
    queryKey: ["files", address.projectId, address.fileId, "versions"],
    queryFn: async ({ pageParam: skip }) => {
      const { data } = await client.GET(
        "/projects/{id}/files/{file_id}/versions",
        {
          params: { path: makePath(address), query: { skip, limit: LIMIT } },
        },
      );
      return data!.data as FileVersion[];
    },
    initialPageParam: 0,
    getNextPageParam: findNextSkip,
    select: ({ pages }) => pages.flat(),
  });
}

/** A version with its content, which never changes. */
export function getVersionQuery(address: FileAddress, versionId: string) {
  return queryOptions({
    queryKey: ["open-version", versionId],
    queryFn: async () => {
      const { data } = await client.GET(
        "/projects/{id}/files/{file_id}/versions/{version_id}",
        { params: { path: { ...makePath(address), version_id: versionId } } },
      );
      return data!;
    },
    staleTime: Infinity,
  });
}

/** Deletes a version, which makes room. The file stays as it is. */
export async function deleteVersion(address: FileAddress, versionId: string) {
  await client.DELETE("/projects/{id}/files/{file_id}/versions/{version_id}", {
    params: { path: { ...makePath(address), version_id: versionId } },
  });
}

/** Keeps what a file is now as a version, or finds the last one if nothing has changed since. */
export async function createVersion(
  address: FileAddress,
  message = "",
): Promise<OpenFileVersion> {
  const { data } = await client.POST(
    "/projects/{id}/files/{file_id}/versions",
    { params: { path: makePath(address) }, body: { message } },
  );
  return data!;
}

function makePath({ projectId, fileId }: FileAddress) {
  return { id: projectId, file_id: fileId };
}
