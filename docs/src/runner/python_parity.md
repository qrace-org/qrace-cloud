# The runner against tergite-backend

The last comparison of the runner with the backend in Python that it comes from, made at commit 9326f4aa of
[tergite-backend](https://github.com/tergite/tergite-backend), the last to hold both, on an
Apple M1 Pro (8 cores, 16 GB) with macOS 27.3. The Python backend and the harnesses that
compare with it were removed after it; check out that commit to run them again.

What the rewrite gained and cost overall is in
[rewrite_gains_and_costs.md](./rewrite_gains_and_costs.md).

## Behaviour

| Comparison | What it covers | Differences |
| --- | --- | --- |
| `python -m tests.parity.run <qrace-runner>` | 558 requests to both APIs on the same env files: answers, events to MSS, rows written | 0 |
| `python -m tests.parity.lifecycle <qrace-runner>` | 15 jobs and a recalibration through `qrace-runner start` and `main.py start`: states, results, events | 0 |
| `qrace-runner-device` differential | 5611 circuit cases on 14 devices, qrace-control's corpus for a backend among them: reading, upload checks, compiled programs | 0 |
| `qrace-runner-results` differential | result files, object by object, and job results, byte for byte | 0 |
| `qrace-runner-executor` differential | jobs on the twin: durations, measurements to the bit, results | 0 |

The test suites, all passing:

| Suite | Result |
| --- | --- |
| Python, `pytest tests -m "not real_time"` | 1156 passed, 1 skipped |
| Python, `pytest tests -m real_time` | 16 passed |
| Python, full recalibration | 1 passed |
| Rust, `cargo test --workspace` | 427 passed, 6 ignored (the differential and timing comparisons, and the full recalibration) |
| Rust, full recalibration | 1 passed |

## Performance

`python -m tests.parity.perf <qrace-runner> --runs 5`: each runner serving `system_test` and `sim_1q`,
with a mock MSS, the medians of five runs.

| Figure | Python | Rust |
| --- | --- | --- |
| start until every worker is ready (s) | 5.57 | 0.05 |
| memory of its processes, idle (MB) | 796 | 75 |
| memory of its processes, after the jobs (MB) | 816 | 105 |
| `system_test` upload to result, p50 (ms) | 84.4 | 59.6 |
| `system_test` upload to result, p95 (ms) | 95.8 | 61.8 |
| `system_test` queued jobs a second | 17.6 | 24.4 |
| `sim_1q` upload to result, p50 (ms) | 111.8 | 87.0 |
| `sim_1q` upload to result, p95 (ms) | 116.9 | 89.3 |
| `sim_1q` queued jobs a second | 12.4 | 16.0 |

The check of an upload and its preprocessing (`qrace-runner-device`'s timing comparison), milliseconds
a circuit, medians:

| Job | Upload, Python | Upload, Rust | Preprocessing, Python | Preprocessing, Rust |
| --- | --- | --- | --- | --- |
| bell | 0.205 | 0.085 | 0.743 | 0.379 |
| 20 layers | 0.756 | 0.488 | 3.441 | 2.334 |
| 200 layers | 6.107 | 4.382 | 30.322 | 22.056 |
| loop of 1000 | 3.129 | 1.629 | 15.302 | 10.431 |
| pulse-level | 0.297 | 0.108 | 0.613 | 0.231 |
| job of 100 bells | 0.175 | 0.071 | 0.664 | 0.359 |

## Where they differ

What the comparisons do not count:

- A preprocessed job's metadata is JSON, not a pickle.
- The results file is `.npz`, not HDF5: see [the results file](./executors.md#the-results-file). The HDF5 files of jobs that
  ran before an upgrade stay on disk until their jobs are deleted, and are not downloaded.
- A shot's memory holds registers of 64 or more classical bits whole, where the Python
  runner's integers overflow.
- Errors that the Python backend reported as a bare Python exception are worded differently in
  logs and in a recalibration's `error`.
- A worker stuck past a stage's time limit exits and is restarted at once, as Rust cannot
  interrupt it.
- There is no `--workers` and no `--reload`.
- The proxy to MSS comes from the environment only, not the macOS system settings.
