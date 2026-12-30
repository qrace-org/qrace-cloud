# Roadmap

What is left to do. The commit that finishes an item deletes it here, and one that finds or leaves a gap adds it.

## 1. Before the first release

- The pages that are still in `ui/old`: sending circuits from the browser and their results, the administrators' pages, and the
  first page.
- The toolkit from crates.io. Until then `runner/Cargo.toml` takes it from a commit.
- The version of each runner on the administrators' pages, with those that differ from the cloud's.

## 2. The cloud

- Lists of more than 200 entries in one answer.
- The number of members in the list of projects.
- A cloud is one process. Several would share the links of the runners, over the database or a queue.

## 3. The runner

- A command that connects a runner to a cloud: today one copies two keys and names the cloud in `runner.env`.
- A runner whose laboratory chooses what its cloud may do: administer the device or not, send pulses or not.
- A delay or a barrier on a frame that is not calibrated leaves no operation, and the control library takes its name for a
  qubit's, so the runner converts such a circuit twice to have the pulse limits refuse it.
