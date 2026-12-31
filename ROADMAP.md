# Roadmap

What is left to do. The commit that finishes an item deletes it here, and one that finds or leaves a gap adds it.

## 1. Before the first release

- The toolkit from crates.io. Until then `runner/Cargo.toml` takes it from a commit.

## 2. The cloud

- Lists of more than 200 entries in one answer.
- The number of members in the list of projects.
- Who decided on a request: the cloud keeps it, and its API does not say it.
- Open pages learn of some changes only when they are shown again: an announcement that starts later or ends, a notice that is
  read in another tab, a request that another administrator decided, and how many jobs wait for a chip.
- A cloud is one process. Several would share the links of the runners, over the database or a queue.

## 3. The runner

- The list of calibrations has the steps of each. For a chip of about a hundred qubits that calibrates parts of itself every hour, it
  grows to megabytes, so the steps should be asked for one calibration at a time.
- A runner whose laboratory chooses what its cloud may do: administer the device or not, send pulses or not.
- A delay or a barrier on a frame that is not calibrated leaves no operation, and the control library takes its name for a
  qubit's, so the runner converts such a circuit twice to have the pulse limits refuse it.
