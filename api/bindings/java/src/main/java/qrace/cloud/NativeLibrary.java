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

package qrace.cloud;

import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.net.URL;
import java.net.URLConnection;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.Locale;

/** The library the generated layer calls, which the package has in it for each system. */
final class NativeLibrary {
    /** The system property that names the file the generated layer opens. */
    private static final String FILE_PROPERTY = "qrace.cloud.library";
    /** The class of the generated layer that opens the library, once Java has a first need of it. */
    private static final String OPENING_CLASS = "qrace.cloud.generated.Native";

    private static boolean isLoaded;

    private NativeLibrary() {
    }

    /**
     * Opens the library, if it is not open yet: the one a user names by the system property, or else the
     * one of the package. A class whose methods may be the first to call the library starts with this.
     */
    static synchronized void load() {
        if (isLoaded) {
            return;
        }
        // Each class loader has a NativeLibrary of its own, and all of them have the same properties.
        synchronized (System.getProperties()) {
            if (System.getProperty(FILE_PROPERTY) == null) {
                loadFromPackage();
            }
        }
        isLoaded = true;
    }

    /** Opens the library of the package from a file, which is gone once it is open. */
    private static void loadFromPackage() {
        try {
            Path file = Files.createTempFile("qrace-cloud", null);
            try {
                copyLibrary(file);
                System.setProperty(FILE_PROPERTY, file.toString());
                Class.forName(OPENING_CLASS);
            } catch (ExceptionInInitializerError | ClassNotFoundException error) {
                throw refuse("The library of qrace-cloud cannot be opened: " + error.getCause(), error);
            } finally {
                System.clearProperty(FILE_PROPERTY);
                Files.delete(file);
            }
        } catch (IOException error) {
            throw new UncheckedIOException(error);
        }
    }

    /** Copies the library for this system out of the package. */
    private static void copyLibrary(Path file) throws IOException {
        String system = getSystem();
        String name = "native/" + system + "/" + System.mapLibraryName("qrace_cloud_ffi");
        URL place = NativeLibrary.class.getResource(name);
        if (place == null) {
            throw refuse("The package of qrace-cloud has no library for " + system + ".", null);
        }
        URLConnection connection = place.openConnection();
        // Java shares a jar it has cached among class loaders, and the first that is closed closes it for all.
        connection.setUseCaches(false);
        try (InputStream library = connection.getInputStream()) {
            Files.copy(library, file, StandardCopyOption.REPLACE_EXISTING);
        }
    }

    /** The system this runs on, as the package names it: {@code linux-amd64}. */
    private static String getSystem() {
        String name = System.getProperty("os.name").toLowerCase(Locale.ROOT);
        String family = name.startsWith("mac") ? "macos" : name.replace(' ', '-');
        return family + "-" + System.getProperty("os.arch");
    }

    /** Makes the error of a library that is not there, or cannot be opened. */
    private static UnsatisfiedLinkError refuse(String message, Throwable cause) {
        UnsatisfiedLinkError error = new UnsatisfiedLinkError(message);
        error.initCause(cause);
        return error;
    }
}
