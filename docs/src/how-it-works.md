# How it works together

- **The cloud**, `qrace-cloud`, is a server on the internet. It gives people accounts and projects, serves the web pages, and
  passes circuits on to the runners of many chips.
- **A runner**, `qrace-runner`, is a server beside the instruments of a chip. It takes circuits as jobs, decides whose turn it
  is, runs them, keeps the results and calibrates the chip.
- **The toolkit**, [qrace](https://qrace-org.github.io/qrace/latest/), is made of libraries. The runner turns circuits into
  pulses and calibrates with them, and people use them in their programs to build and send circuits.

## Which computer runs what

![What runs on which computer, in three set-ups](drawings/machines.svg)

- **On a laptop**, a runner has a simulated chip and answers that laptop only.
- **In one laboratory**, the runner is a service on the computer beside the instruments. Colleagues send jobs over the network,
  each with [a key](#with-a-key).
- **With a cloud**, people have accounts at one address and choose among several chips, which can be in different places. Each
  runner connects to the cloud, so a laboratory opens no port to the internet. [The tutorial](tutorial.md) sets one up on a
  laptop.

## Which versions work together

The cloud and a runner of the same year and minor version work together, as 2027.1.0 and 2027.1.3 do. A runner and its cloud
tell each other their versions when they connect, and both log it if these differ.

## Who may send a job

There are three ways in.

### Through a cloud

![A job on its way through a cloud](drawings/access-by-cloud.svg)

The cloud knows the people, and the runner knows its cloud. Circuits and results pass through the cloud, over a connection
that the runner has opened. The runner does only what its cloud has signed.

### With a key

![A job allowed in by a client's key](drawings/access-by-key.svg)

Without a cloud, a program makes a pair of keys. It gives the public one to the runner's administrator and signs every
request with the private one, which never leaves its computer. The runner checks that the request is signed by that key,
is recent, has not been sent before and comes from an allowed network.

### Through tergite-frontend

![A job allowed in by the token of tergite-frontend](drawings/access-by-token.svg)

A runner also works with [tergite-frontend](https://github.com/tergite/tergite-frontend), in place of a cloud. For each job
the runner gives it a token that is good for that job only. The circuits go straight to the runner, which must be reachable.

[Access](runner/auth.md) has the details of the last two.
