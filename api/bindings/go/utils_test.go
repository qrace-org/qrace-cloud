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

package cloud_test

import (
	"errors"
	"fmt"
	"net"
	"strings"
	"testing"

	"github.com/qrace-org/qrace-go/cloud"
)

const configFormat = `
server = { url = "http://127.0.0.1:%[2]d", address = "127.0.0.1:%[2]d", folder = "%[1]s" }
database.url = "sqlite://%[1]s/cloud.db"
accounts.admins = ["root@example.com"]
`

// ownCloud is a cloud that is served in a folder of its own, and its administrator's way to it.
type ownCloud struct {
	config string
	server *cloud.Server
	cloud  *cloud.Cloud
}

// startCloud starts a cloud that ends with the test.
func startCloud(t *testing.T) ownCloud {
	t.Helper()
	config := fmt.Sprintf(configFormat, t.TempDir(), findPort(t))
	server, err := cloud.StartServer(config)
	if err != nil {
		t.Fatalf("StartServer: %v", err)
	}
	t.Cleanup(server.Stop)
	options := cloud.TokenOptions{IsForEverything: true}
	return ownCloud{config, server, connect(t, server, createToken(t, config, "root@example.com", options))}
}

// createToken makes a token, or ends the test.
func createToken(t *testing.T, config, email string, options cloud.TokenOptions) string {
	t.Helper()
	token, err := cloud.CreateToken(config, email, options)
	if err != nil {
		t.Fatalf("CreateToken: %v", err)
	}
	return token
}

// connect is a user's way to a cloud, or that of nobody if the token is empty.
func connect(t *testing.T, server *cloud.Server, token string) *cloud.Cloud {
	t.Helper()
	connected, err := cloud.Connect(server.URL(), token)
	if err != nil {
		t.Fatalf("Connect: %v", err)
	}
	return connected
}

// ask is the object that a cloud answers, or nil if it only says that it is done.
func ask(t *testing.T, asked *cloud.Cloud, operation string, arguments cloud.Arguments) map[string]any {
	t.Helper()
	answer, err := asked.Call(operation, arguments)
	if err != nil {
		t.Fatalf("%s: %v", operation, err)
	}
	if answer == nil {
		return nil
	}
	return answer.(map[string]any)
}

// expectError checks the kind of an error, and that it says some words.
func expectError(t *testing.T, err error, kind cloud.ErrorKind, words string) {
	t.Helper()
	if !errors.Is(err, &cloud.Error{Kind: kind}) || !strings.Contains(err.Error(), words) {
		t.Errorf("got the error %v, not one of the kind %v with %q", err, kind, words)
	}
}

// findPort is a port of this machine that was free a moment ago.
func findPort(t *testing.T) int {
	t.Helper()
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatalf("Listen: %v", err)
	}
	defer listener.Close()
	return listener.Addr().(*net.TCPAddr).Port
}
