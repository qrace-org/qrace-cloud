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

import { queryOptions } from "@tanstack/react-query";
import { client } from "./client";
import type { components } from "./schema";
import { getWholeList } from "./whole-list";

export type Project = components["schemas"]["Project"];
export type Member = components["schemas"]["Member"];
export type NewProject = components["schemas"]["NewProject"];
export type ProjectPatch = components["schemas"]["ProjectPatch"];

/** The most characters that the cloud takes in the texts of a project. */
export const MAX_NAME = 100;
export const MAX_DESCRIPTION = 2000;
/** How often to ask for a project that is not wholly encrypted yet, as the cloud does not tell when it is. */
export const POLL_MILLISECONDS = 10_000;

/** One's own projects: "Personal", whose name in the cloud is one's email, and then the others by name. */
export const projectsQuery = queryOptions({
  queryKey: ["projects"],
  queryFn: async () => {
    const projects = await getWholeList(async (part) => {
      const { data } = await client.GET("/projects", {
        params: { query: part },
      });
      return data!.data;
    });
    const shared = projects.filter((project) => !project.is_personal);
    const personal = projects.filter((project) => project.is_personal);
    return [
      ...personal.map((project) => ({ ...project, name: "Personal" })),
      ...shared,
    ];
  },
  refetchInterval: ({ state }) =>
    state.data?.some(({ has_clear_copies }) => has_clear_copies)
      ? POLL_MILLISECONDS
      : false,
});

/** The projects of everyone, by name. Only administrators may ask. */
export const allProjectsQuery = queryOptions({
  queryKey: ["projects", "all"],
  queryFn: () =>
    getWholeList(async (part) => {
      const { data } = await client.GET("/projects", {
        params: { query: { ...part, all: true } },
      });
      return data!.data;
    }),
});

/** The members of a project, by email. */
export function getMembersQuery(projectId: string) {
  return queryOptions({
    queryKey: ["projects", projectId, "members"],
    queryFn: async () => {
      const { data } = await client.GET("/projects/{id}/members", {
        params: { path: { id: projectId } },
      });
      return data!;
    },
  });
}

/** The name of a project that one was invited to. */
export function getProjectNameQuery(id: string) {
  return queryOptions({
    queryKey: ["projects", id, "name"],
    queryFn: async () => {
      const { data } = await client.GET("/projects/{id}/name", {
        params: { path: { id } },
      });
      return data!.name;
    },
  });
}

/** Adds somebody to a project, who has signed in to the cloud before. */
export async function addMember(projectId: string, email: string) {
  await client.POST("/projects/{id}/members", {
    params: { path: { id: projectId } },
    body: { email },
  });
}

/** Takes somebody out of a project, or oneself, with their tokens for it. */
export async function removeMember(projectId: string, userId: string) {
  await client.DELETE("/projects/{id}/members/{user_id}", {
    params: { path: { id: projectId, user_id: userId } },
  });
}

/** Makes a project for somebody who has signed in to the cloud before. Only administrators may. */
export async function createProject(project: NewProject) {
  await client.POST("/projects", { body: project });
}

/** Changes a project. Its owner may give it another name, description or owner, and an administrator the rest too. */
export async function updateProject(id: string, patch: ProjectPatch) {
  await client.PATCH("/projects/{id}", {
    params: { path: { id } },
    body: patch,
  });
}

/** Deletes a project, with its tokens and the time that it has left. */
export async function deleteProject(id: string) {
  await client.DELETE("/projects/{id}", { params: { path: { id } } });
}

/** Whether only its members can open all that is in a project, also what was there before it was encrypted. */
export function isWhollyEncrypted({ is_encrypted, has_clear_copies }: Project) {
  return is_encrypted && !has_clear_copies;
}

/** Writes the names of projects into a sentence. */
export function formatNames(projects: { name: string }[]): string {
  return projects.map(({ name }) => `“${name}”`).join(", ");
}

export function getProjectStatus({ is_active }: Project) {
  return is_active ? "active" : "disabled";
}
