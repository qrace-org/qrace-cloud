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
	"encoding/json"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"strconv"
	"sync"
	"testing"

	"github.com/qrace-org/qrace-go/cloud"
)

func TestAProgramAsksACloud(t *testing.T) {
	own := startCloud(t)
	project := ask(t, own.cloud, "create_project", cloud.Arguments{"name": "Notes ♫", "owner_email": "root@example.com"})

	changed := ask(t, own.cloud, "change_project", cloud.Arguments{"id": project["id"], "description": "On the engine"})
	listed := ask(t, own.cloud, "list_projects", cloud.Arguments{"all": true, "limit": 1})
	deleted := ask(t, own.cloud, "delete_project", cloud.Arguments{"id": project["id"]})

	if changed["name"] != "Notes ♫" || changed["description"] != "On the engine" {
		t.Errorf("the project was changed to %v", changed)
	}
	if len(listed["data"].([]any)) != 1 {
		t.Errorf("got the projects %v", listed)
	}
	if deleted != nil {
		t.Errorf("deleting gave %v", deleted)
	}
}

func TestCircuitsAreCheckedBeforeThereIsAJob(t *testing.T) {
	own := startCloud(t)
	project := ask(t, own.cloud, "create_project",
		cloud.Arguments{"name": "Bell pairs", "owner_email": "root@example.com", "qpu_seconds": 60})
	circuits := []map[string]string{{"name": "bell", "qasm": "h $0"}}
	params := map[string]any{"circuits": circuits, "shots": 1}

	_, err := own.cloud.Call("check_circuits",
		cloud.Arguments{"name": "loke", "project_id": project["id"], "params": params})

	expectError(t, err, cloud.NotFound, "there is no device")
}

func TestSeveralGoroutinesAskWithOneClient(t *testing.T) {
	own := startCloud(t)
	var asking sync.WaitGroup

	for range 4 {
		asking.Add(1)
		go func() {
			defer asking.Done()
			answer, err := own.cloud.Call("get_me", nil)
			if err != nil {
				t.Errorf("get_me: %v", err)
				return
			}
			if email := answer.(map[string]any)["email"]; email != "root@example.com" {
				t.Errorf("got the email %v", email)
			}
		}()
	}
	asking.Wait()
}

func TestWhatACloudGivesGoesIntoAFile(t *testing.T) {
	own := startCloud(t)
	file := filepath.Join(t.TempDir(), "me.json")

	if err := own.cloud.Download("get_my_data", file, nil); err != nil {
		t.Fatalf("Download: %v", err)
	}

	text, err := os.ReadFile(file)
	if err != nil {
		t.Fatalf("ReadFile: %v", err)
	}
	var written struct{ User struct{ Email string } }
	if err := json.Unmarshal(text, &written); err != nil || written.User.Email != "root@example.com" {
		t.Errorf("the file has %s (%v)", text, err)
	}
}

func TestAFailureSaysWhatAndWhy(t *testing.T) {
	own := startCloud(t)

	for _, failure := range []struct {
		operation string
		arguments cloud.Arguments
		kind      cloud.ErrorKind
		words     string
	}{
		{"get_project", cloud.Arguments{"id": "none"}, cloud.NotFound, "there is no project"},
		{"get_projcet", nil, cloud.InvalidInput, "no operation"},
		{"get_project", cloud.Arguments{"nam": 1}, cloud.InvalidInput, "it takes id"},
		{"get_data", cloud.Arguments{"id": "none"}, cloud.InvalidInput, "download it"},
		{"get_project", cloud.Arguments{"id": math.NaN()}, cloud.InvalidInput, "JSON"},
		{"get_\x00project", nil, cloud.InvalidInput, "zero byte"},
	} {
		_, err := own.cloud.Call(failure.operation, failure.arguments)
		expectError(t, err, failure.kind, failure.words)
	}
}

func TestATokenIsForJobsUnlessItIsForEverything(t *testing.T) {
	own := startCloud(t)
	token := createToken(t, own.config, "ada@example.com", cloud.TokenOptions{Days: 1})
	asked := connect(t, own.server, token)

	jobs := ask(t, asked, "list_jobs", nil)
	_, projectsErr := asked.Call("list_projects", nil)
	_, nobodyErr := connect(t, own.server, "").Call("list_jobs", nil)

	if data, ok := jobs["data"].([]any); !ok || len(data) != 0 {
		t.Errorf("got the jobs %v", jobs)
	}
	expectError(t, projectsErr, cloud.Forbidden, "")
	expectError(t, nobodyErr, cloud.Unauthenticated, "")
}

func TestACloudIsThereUntilItIsStopped(t *testing.T) {
	own := startCloud(t)
	asked := connect(t, own.server, "")

	health := ask(t, asked, "get_health", nil)
	_, secondErr := cloud.StartServer(own.config)
	own.server.Stop()
	own.server.Stop()
	_, stoppedErr := asked.Call("get_health", nil)

	if health["status"] != "ok" {
		t.Errorf("got the health %v", health)
	}
	expectError(t, secondErr, cloud.Unavailable, "cannot serve on")
	expectError(t, stoppedErr, cloud.Unavailable, "")
}

func TestAConfigurationThatMakesNoSenseIsRefused(t *testing.T) {
	_, err := cloud.StartServer("port = 1")

	expectError(t, err, cloud.InvalidInput, "port")
}

func TestTheOperationsSayWhatTheyTake(t *testing.T) {
	operations, err := cloud.ListOperations()
	if err != nil {
		t.Fatalf("ListOperations: %v", err)
	}

	for _, operation := range operations {
		if operation.Name == "get_data" {
			if !reflect.DeepEqual(operation.Takes, []string{"id"}) || operation.Gives != "file" {
				t.Errorf("got %+v", operation)
			}
			return
		}
	}
	t.Errorf("get_data is not among %v", operations)
}

func TestTheExampleSharesTime(t *testing.T) {
	example := exec.Command("go", "run", "./examples/share_time", t.TempDir(), strconv.Itoa(findPort(t)))
	example.Stderr = os.Stderr

	printed, err := example.Output()

	if err != nil || string(printed) != "Bell pairs has 60.0 seconds\nrefused: there is no project\n" {
		t.Errorf("the example printed %q (%v)", printed, err)
	}
}
