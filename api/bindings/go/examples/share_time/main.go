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

// Command share_time starts a cloud on this machine, and shares time on its devices as an
// administrator.
//
//	go run ./examples/share_time FOLDER PORT
//
// The cloud keeps its files in the folder.
package main

import (
	"errors"
	"fmt"
	"os"

	"github.com/qrace-org/qrace-go/cloud"
)

const configFormat = `
server = { url = "http://127.0.0.1:%[2]s", address = "127.0.0.1:%[2]s", folder = "%[1]s/files" }
database.url = "sqlite://%[1]s/cloud.db"
accounts.admins = ["ada@example.com"]
`

// main shares time in the folder and at the port that the command line names.
func main() {
	if len(os.Args) != 3 {
		fmt.Fprintln(os.Stderr, "usage: share_time FOLDER PORT")
		os.Exit(2)
	}
	if err := shareTime(os.Args[1], os.Args[2]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

// shareTime makes a project in a cloud of one's own, and prints it.
func shareTime(folder, port string) error {
	config := fmt.Sprintf(configFormat, folder, port)
	server, err := cloud.StartServer(config)
	if err != nil {
		return err
	}
	defer server.Stop()
	// She does all that she may from here, as if she had signed in.
	token, err := cloud.CreateToken(config, "ada@example.com", cloud.TokenOptions{IsForEverything: true})
	if err != nil {
		return err
	}
	asked, err := cloud.Connect(server.URL(), token)
	if err != nil {
		return err
	}

	answer, err := asked.Call("create_project", cloud.Arguments{
		"name": "Bell pairs", "owner_email": "ada@example.com", "qpu_seconds": 60,
	})
	if err != nil {
		return err
	}
	project := answer.(map[string]any)
	fmt.Printf("%s has %.1f seconds\n", project["name"], project["qpu_seconds"])

	_, err = asked.Call("get_project", cloud.Arguments{"id": "none"})
	if !errors.Is(err, &cloud.Error{Kind: cloud.NotFound}) {
		return fmt.Errorf("a project that is not there gave %v", err)
	}
	fmt.Println("refused:", err)
	return nil
}
