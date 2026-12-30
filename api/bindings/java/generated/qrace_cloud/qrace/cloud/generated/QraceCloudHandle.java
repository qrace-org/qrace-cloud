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
//
// Generated from the abi.json of qrace_cloud by qrace-control-bindgen. Do not edit.

package qrace.cloud.generated;

import java.lang.foreign.MemorySegment;
import java.lang.ref.Cleaner;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.locks.ReentrantLock;

/**
 * Something the library keeps and this side points to. It is freed when it is closed, or
 * when nothing holds it any more; closing it twice is safe, and one that is closed cannot be
 * passed to a function. One call uses it at a time, and a call on another thread waits its
 * turn, unless several may use it at once.
 */
public abstract class QraceCloudHandle implements AutoCloseable {
    private static final Cleaner CLEANER = Cleaner.create();
    private static final AtomicLong LAST_NUMBER = new AtomicLong();

    private final State state;
    private final Cleaner.Cleanable cleanable;
    /** Held by the thread whose call is using the handle, or null if several may. */
    private final ReentrantLock turn;

    /**
     * What a call that takes several handles orders them by to wait for its turn with each: see
     * `Memory.Uses`. No two handles have one number, and it never changes.
     */
    final long number = LAST_NUMBER.incrementAndGet();

    /** What frees the handle a pointer is to. */
    interface Free {
        void free(MemorySegment pointer);
    }

    QraceCloudHandle(MemorySegment pointer, Free free, boolean isShared) {
        turn = isShared ? null : new ReentrantLock();
        state = new State(pointer, free);
        cleanable = CLEANER.register(this, state);
    }

    public final boolean isClosed() {
        synchronized (state) {
            return state.isClosed;
        }
    }

    /** Frees the handle now, or when the calls that are using it have returned. */
    @Override
    public final void close() {
        synchronized (state) {
            state.isClosed = true;
            if (state.uses > 0) {
                return;
            }
        }
        cleanable.clean();
    }

    /** Waits for the turn of one call to use the handle. Every `acquire` is followed by a `release`. */
    final void acquire() {
        if (turn != null) {
            turn.lock();
        }
        synchronized (state) {
            if (!state.isClosed) {
                state.uses++;
                return;
            }
        }
        endTurn();
        throw new IllegalStateException(getClass().getSimpleName() + " is closed");
    }

    /** The pointer, for a call between its `acquire` and its `release`. */
    final MemorySegment getPointer() {
        return state.pointer;
    }

    final void release() {
        endTurn();
        synchronized (state) {
            state.uses--;
            if (!state.isClosed || state.uses > 0) {
                return;
            }
        }
        cleanable.clean();
    }

    private void endTurn() {
        if (turn != null) {
            turn.unlock();
        }
    }

    /**
     * What is left of a handle once nothing holds it. The cleaner keeps this and not the
     * handle, or the handle would never be let go of.
     */
    private static final class State implements Runnable {
        private final MemorySegment pointer;
        private final Free free;
        private boolean isClosed;
        private int uses;

        State(MemorySegment pointer, Free free) {
            this.pointer = pointer;
            this.free = free;
        }

        /** Run once at most: by `close`, or by the cleaner. */
        @Override
        public void run() {
            free.free(pointer);
        }
    }
}
