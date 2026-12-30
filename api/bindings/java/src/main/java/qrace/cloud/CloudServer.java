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

import qrace.cloud.generated.QraceCloudApi;
import qrace.cloud.generated.QraceCloudServer;

/**
 * A cloud of one's own, which is served from when it is made until it is stopped.
 *
 * <p>It is for tests and trials, and writes no log. One that is to stay is run by the program {@code qrace cloud start}.
 */
public final class CloudServer implements AutoCloseable {
    static {
        NativeLibrary.load();
    }

    private static final int DEFAULT_DAYS = 30;

    private final QraceCloudServer handle;
    private final String url;

    /**
     * Starts a cloud.
     *
     * @param config The text of a configuration file, in TOML.
     * @throws CloudException If the configuration makes no sense, or the database, the files or the address in it cannot
     *     be used.
     */
    public CloudServer(String config) {
        handle = QraceCloudApi.serverStart(Arguments.checkText(config, "config"));
        url = QraceCloudApi.serverGetUrl(handle);
    }

    /** Makes a token as {@link #createToken(String, String, int, boolean)} does, which runs jobs for 30 days. */
    public static String createToken(String config, String email) {
        return createToken(config, email, DEFAULT_DAYS, false);
    }

    /**
     * Makes a token of a user, for whoever runs a cloud and needs no login. The cloud may be running, or not.
     *
     * @param config The text of the cloud's configuration.
     * @param email The email of the user, who is created if there is none.
     * @param days How long the token lives.
     * @param isForEverything Whether it does all that the user may, and not only run jobs in the project that is the
     *     user's alone.
     * @return The token, which the cloud does not keep.
     */
    public static String createToken(String config, String email, int days, boolean isForEverything) {
        Arguments.checkText(config, "config");
        Arguments.checkText(email, "email");
        return QraceCloudApi.createToken(config, email, isForEverything, days);
    }

    /** The address of the cloud, as its configuration has it. */
    public String getUrl() {
        return url;
    }

    /** Stops the cloud once it has answered what it has begun, for at most 10 seconds. A second time does nothing. */
    public void stop() {
        handle.close();
    }

    /** Is {@link #stop}. */
    @Override
    public void close() {
        stop();
    }
}
