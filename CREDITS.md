# Credits

qrace-cloud is by Chalmers Next Labs AB.

## qrace-cloud

### Martin Ahindura

- Architect of the whole: the pages, the cloud and the runner, and how they fit together
- The cloud and the runner, in Rust
- The pages as they are now, with bookings, calibrations and the administration of projects and devices
- The documentation, the tests and the releases

All three parts come from earlier projects, and the people below made those what they are.

## The pages

They began as the dashboard of [tergite-frontend](https://github.com/tergite/tergite-frontend), whose history is in this
repository.

### Martin Ahindura

- System design and specifications of initial version tergite-dashboard
- Development of initial version of tergite-dashboard
- Setup of CI/CD pipeline configurations for both GitLab and GitHub
- Setup of docker configurations
- End-to-end test set up
- Merging of tergite-dashboard with tergite-mss to be served as one application
- Authentication/Authorization using project tokens
- Secure websocket connection between mss and backend

### Pontus Vikstål

- UI/UX design of initial version of tergite-dashboard
- Development of initial version of tergite-dashboard

### Sofie Skönvall

- UI/UX design of initial version of tergite-dashboard

### Raiyan Yahya

- End-to-end test set up

### QPI

The graph of a calibration's steps follows that of [QPI](https://github.com/sopherapps/qpi), by Martin Ahindura.

### Chalmers University of Technology Bachelors Project

The dashboard got a few inspirations from this project.

Title: "Design & build a web interface for a quantum computer"

Supervisors:

- **Miroslav Dobsicek**
- **Sandro Stucki**

Students:

- **Vlad Dragos**
- **Jamal Aldiwani**
- **David Andreasson**
- **Karl Gunnarsson**
- **Alexander Jyborn**
- **Lucas Karlsson**

Integration to tergite:

- **Abdullah-Al Amin**
- **Martin Ahindura**

## The cloud

It is a rewrite of MSS, the server of [tergite-frontend](https://github.com/tergite/tergite-frontend).

### Miroslav Dobsicek

The first version of the tergite-mss

### Chalmers University of Technology Bachelors Project

Title: "Constructing a Modular System for Storing and Serving Data from Quantum Computers"
Supervisors: 

- **Miroslav Dobsicek**
- **Sandro Stucki**

Students:

- **Simon Genne**
- **Arvid Holmqvist**
- **Bashar Oumari**
- **Jakob Ristner**
- **Björn Rosengren**
- **Jakob Wik**

Integration to tergite:

- **Abdullah-Al Amin**
- **Nicklas Botö**
- **Fabian Forslund**

### Martin Ahindura

Added the Authentication/Authorization/Accounting features

- Authentication via JWT tokens in cookies
- Authentication via JWT tokens in Authorization header
- Role-based authorization via JWT tokens
- Project-based authorization via app tokens saved in the database
- Project-based tracking of QPU usage in terms of durations of experiments
- Integration with [Puhuri HPC/cloud allocation service](https://puhuri.io/)
- Secure connections between backend and frontend via websockets

Added integration test suite plus CI/CD
Implemented version v2 of the API

### Adilet Tuleuov

Implemented parts of version v2 of the API

### fastapi-users

The library with which MSS signed people in began as a copy of
[fastapi-users](https://github.com/fastapi-users/fastapi-users) 14.0.2 by François Voron, under the MIT License. The cloud has
none of its code.

## The runner

It is a rewrite of [tergite-backend](https://github.com/tergite/tergite-backend), whose history is in
[qrace](https://github.com/qrace-org/qrace).

### Miroslav Dobsicek

- The first version of the tergite-backend
- Support for [Labber](https://www.keysight.com/us/en/products/software/application-sw/labber-software.html)
- Original FIFO queueing

### Axel Andersson

- Support for [quantify-scheduler](https://quantify-os.org/docs/quantify-scheduler)

### David Wahlstedt

- Device configuration setup
- Data storage in redis

### Abdullah-Al Amin

- Integration of Bachelors students' project on data visualization
- Data storage in redis

### Martin Ahindura

- Authenticated and authorized requests to/from clients including 
  [MSS](https://github.com/tergite/tergite-mss) and the general internet.
- Tracking of execution time of jobs
- Hardware configuration clean up with YAML and TOML
- integration test suite plus CI/CD
- Simplification of data storage in redis
- Advanced queue supporting both booked time slots and FIFO (first in, first out), inspired by
  [IBM's Session mode](https://quantum.cloud.ibm.com/docs/en/ibm-quantum-compute/execution-modes)

### Nicklas Botö

- Integration of Bachelors students' project on data visualization
- Support for simulator backend

### Fabian Forslund

- Integration of Bachelors students' project on data visualization
- Support for simulator backend

### Pontus Vikstål

- Implemented the Qiskit pulse simulator

### Stefan Hill

- Implemented the Qiskit pulse simulator

### Adilet Tuleuov

- Implemented the Qiskit pulse simulator
- Hardware configuration cleanup with TOML

### Andreas Bengtsson

- Contributions to tergite-backend

### qpi-driver

- In tergite-backend, the translation of gate-level circuits into native gates, their quantify schedules and the coupler's CZ
  followed those of [qpi-driver](https://github.com/sopherapps/qpi), by Martin Ahindura, under the MIT License. qrace-control
  does this now, with code of its own.

## The toolkit

The runner is built with qrace-control and qrace-tuner, which have
[credits of their own](https://github.com/qrace-org/qrace/blob/main/CREDITS.md).
