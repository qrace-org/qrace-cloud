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

package qrace.cloud.tests;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.lang.reflect.InvocationTargetException;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.List;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import org.junit.jupiter.api.Test;
import qrace.cloud.Cloud;

/** The jar: that its library is opened, and what is in it. */
class PackageTests {
    private static final URL JAR = Cloud.class.getProtectionDomain().getCodeSource().getLocation();

    /** A class loader of its own has opened no library yet, whichever tests ran before. */
    @Test
    void the_library_is_opened_whichever_class_is_used_first() throws Exception {
        try (var loader = new URLClassLoader(new URL[] {JAR}, ClassLoader.getPlatformClassLoader())) {
            var start = loader.loadClass("qrace.cloud.CloudServer").getConstructor(String.class);

            var error = assertThrows(InvocationTargetException.class, () -> start.newInstance("port = 1"));

            assertEquals("CloudException", error.getCause().getClass().getSimpleName());
        }
    }

    @Test
    void nothing_in_the_package_says_in_which_folders_it_was_built() throws Exception {
        String home = System.getProperty("user.home");
        String cargoHome = System.getenv().getOrDefault("CARGO_HOME", home + "/.cargo");
        Path repository = Path.of("../../..").toRealPath();
        List<String> folders = List.of(repository + "/", home + "/", cargoHome + "/");

        try (JarFile jar = new JarFile(Path.of(JAR.toURI()).toFile())) {
            for (JarEntry entry : jar.stream().toList()) {
                byte[] bytes = jar.getInputStream(entry).readAllBytes();
                String content = new String(bytes, StandardCharsets.ISO_8859_1);
                for (String folder : folders) {
                    assertFalse(content.contains(folder), () -> entry + " has " + folder + " in it");
                }
            }
        }
    }
}
