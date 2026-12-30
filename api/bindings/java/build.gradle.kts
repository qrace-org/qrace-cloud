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

plugins {
    `java-library`
    `maven-publish`
}

group = "io.github.qrace-org"
version = "2027.1.0-rc.5"

/** The first Java with the Foreign Function & Memory API. */
val javaVersion = 22

java {
    withSourcesJar()
    withJavadocJar()
}

sourceSets.main {
    java.srcDir("generated/qrace_cloud")
}

tasks.withType<JavaCompile>().configureEach {
    options.release = javaVersion
    options.compilerArgs.addAll(listOf("-Xlint:all", "-Xdoclint:all,-missing", "-Werror"))
}

// The libraries that scripts/build-library.sh built: native/<system>/<file>.
tasks.processResources {
    from("native") {
        into("qrace/cloud/native")
    }
}

// Whoever gets a jar gets its licence too, and the notices of the code in it.
tasks.withType<Jar>().configureEach {
    metaInf {
        from("../../LICENSE", "../../NOTICE")
    }
}

// The generated layer is no part of what a user calls: the docs see its classes, and do not show them.
tasks.javadoc {
    exclude("module-info.java", "qrace/cloud/generated/**")
    classpath += sourceSets.main.get().output
    modularity.inferModulePath = false
    (options as StandardJavadocDocletOptions).addBooleanOption("Xdoclint:all,-missing", true)
}

publishing {
    publications {
        create<MavenPublication>("package") {
            from(components["java"])
            pom {
                name = "qrace cloud"
                url = "https://qrace-org.github.io/qrace"
                description = "Asks a cloud of qrace for its devices, bookings, projects and jobs, and runs a cloud of one's own."
                licenses {
                    license {
                        name = "Apache-2.0"
                        url = "https://www.apache.org/licenses/LICENSE-2.0"
                    }
                }
                developers {
                    developer {
                        name = "Chalmers Next Labs AB"
                        organization = "Chalmers Next Labs AB"
                        email = "contact@quantum.chalmersnextlabs.se"
                    }
                }
                scm {
                    url = "https://github.com/qrace-org/qrace"
                    connection = "scm:git:https://github.com/qrace-org/qrace.git"
                    developerConnection = "scm:git:ssh://git@github.com/qrace-org/qrace.git"
                }
            }
        }
    }
    // A folder, which a project takes the package from until it is published.
    repositories {
        maven {
            name = "folder"
            url = uri("packages")
        }
    }
}
