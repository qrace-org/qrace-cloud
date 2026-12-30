// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! The example configs, which provisioning installs for a device on clusters, start an
//! executor as they are

mod common;

use common::on_large_stack;
use qrace_backend_calibrator::CalibrationFiles;
use qrace_backend_config::Calibrator;
use qrace_backend_config::device_parameters::BackendConfig;
use qrace_backend_executor::{ExecutorOptions, QraceControlExecutor, Timeouts};

#[test]
fn an_executor_starts_on_the_examples_as_they_are() {
    on_large_stack(|| {
        let folder = tempfile::tempdir().unwrap();
        let root = |name: &str| {
            std::path::Path::new(env!("REPOSITORY_ROOT"))
                .to_path_buf()
                .join(name)
        };
        let seed_file = folder.path().join("seed.toml");
        std::fs::copy(root("examples/calibration.seed.example.toml"), &seed_file).unwrap();
        // the clusters of the example are not reached until a job runs
        let executor = QraceControlExecutor::new(ExecutorOptions {
            hardware_config_file: root("examples/hardware-config.example.json"),
            instruments_file: root("examples/instruments.example.yml"),
            backend_config: BackendConfig::from_toml(
                &root("examples/backend_config.example.toml"),
                &seed_file,
            )
            .unwrap(),
            data_dir: folder.path().join("data"),
            calibration: CalibrationFiles {
                seed_file,
                device_config: root("examples/calib_device_config.example.toml"),
                spi_config: root("examples/spi_config.example.toml"),
                node_config: root("examples/node_config.example.toml"),
            },
            calibrator: Calibrator::QraceTuner,
            timeouts: Timeouts::default(),
        })
        .unwrap();

        assert!(!executor.is_simulated());
    });
}
