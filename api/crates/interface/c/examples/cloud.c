/*
 * This code is part of qrace.
 *
 * (C) Copyright Chalmers Next Labs AB 2026
 *
 * This code is licensed under the Apache License, Version 2.0. You may
 * obtain a copy of this license in the LICENSE file in the root directory
 * of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
 *
 * Any modifications or derivative works of this code must retain this
 * copyright notice, and modified files need to carry a notice indicating
 * that they have been altered from the originals.
 */

/* Starts a cloud on this machine, and shares time on its devices as an administrator.
 *
 *     cc cloud.c -I ../include -L <folder of the library> -lqrace_cloud_ffi -o cloud
 *     ./cloud <folder for its files> <port>
 */

#include <stdio.h>
#include <stdlib.h>

#include "qrace_cloud.h"

/* Ends the program with the reason if a call failed. */
static void check(QraceCloudStatus status) {
  if (status != QRACE_CLOUD_OK) {
    fprintf(stderr, "error %d: %s\n", (int)status, qrace_cloud_last_error_message());
    exit(1);
  }
}

int main(int argc, char **argv) {
  if (argc != 3) {
    fprintf(stderr, "usage: %s <folder> <port>\n", argv[0]);
    return 2;
  }
  char config[2048];
  snprintf(config, sizeof config,
           "server = { url = \"http://127.0.0.1:%s\", address = \"127.0.0.1:%s\", folder = \"%s/files\" }\n"
           "database.url = \"sqlite://%s/cloud.db\"\n"
           "accounts.admins = [\"ada@example.com\"]\n",
           argv[2], argv[2], argv[1], argv[1]);

  QraceCloudServer *server = NULL;
  check(qrace_cloud_server_start(config, &server));
  const char *url = NULL;
  check(qrace_cloud_server_get_url(server, &url));
  printf("a cloud at %s\n", url);

  /* She does all that she may from here, as if she had signed in. */
  char *token = NULL;
  check(qrace_cloud_create_token(config, "ada@example.com", true, 1, &token));
  QraceCloudClient *client = NULL;
  check(qrace_cloud_connect(url, token, &client));

  char *answer = NULL;
  check(qrace_cloud_call(client, "create_project",
                         "{\"name\": \"Bell pairs\", \"owner_email\": \"ada@example.com\", \"qpu_seconds\": 60}",
                         &answer));
  printf("%s\n", answer);
  qrace_cloud_free_string(answer);

  if (qrace_cloud_call(client, "get_project", "{\"id\": \"none\"}", &answer) == QRACE_CLOUD_NOT_FOUND) {
    printf("refused: %s\n", qrace_cloud_last_error_message());
  }

  qrace_cloud_client_free(client);
  qrace_cloud_free_string(token);
  qrace_cloud_server_free(server);
  printf("stopped\n");
  return 0;
}
