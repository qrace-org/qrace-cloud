// swift-tools-version: 6.2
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

import PackageDescription

let package = Package(
    name: "qrace-cloud",
    platforms: [.macOS(.v14)],
    products: [
        .library(name: "QraceCloud", targets: ["QraceCloud"])
    ],
    targets: [
        .binaryTarget(name: "CQraceCloud", path: "lib/CQraceCloud.artifactbundle"),
        .target(
            name: "QraceCloud",
            dependencies: ["CQraceCloud"],
            linkerSettings: [
                .linkedFramework("Security", .when(platforms: [.macOS])),
                .linkedFramework("SystemConfiguration", .when(platforms: [.macOS])),
                .linkedLibrary("dl", .when(platforms: [.linux])),
                .linkedLibrary("m", .when(platforms: [.linux])),
                .linkedLibrary("pthread", .when(platforms: [.linux])),
            ]
        ),
    ]
)
