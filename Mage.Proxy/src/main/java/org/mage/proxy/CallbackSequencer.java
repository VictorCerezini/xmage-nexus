package org.mage.proxy;

import java.util.TreeMap;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import java.util.function.ToIntFunction;
import java.util.function.ToLongFunction;

/**
 * Restores the server's callback order before the proxy processes it.
 * <p>
 * XMage numbers every callback of a session with one contiguous counter
 * ({@code Session.fireCallback}), but the remoting layer can hand them over out of
 * order. On a reconnect the re-asked GAME_SELECT used to overtake its START_GAME /
 * GAME_INIT, was dropped as an event of a foreign game, and the player was left
 * without the prompt the engine was waiting for. Items are released in messageId
 * order; a gap that is not filled in time (a callback the server never delivered)
 * is skipped, so the stream never stalls.
 * <p>
 * Gaps that never fill are normal in play: the server numbers a game update when it
 * queues it and drops it when a newer one replaces it ({@code ClientCallbacksQueue.addUpdate}).
 * So each item says how long it may wait ({@code waitOf}), counted from its own arrival.
 * A prompt that only waited on dropped updates used to sit out a full timeout per gap,
 * one gap after the other, and reached the player about a second after a spell went on
 * the stack.
 */
final class CallbackSequencer<T> {

    /** Wait for an item that going early could harm (see {@link CallbackEvents#gapWaitMs}). */
    static final long GAP_TIMEOUT_MS = 400;
    /** Wait for everything else: covers the remoting threads handing items over out of order. */
    static final long SHORT_GAP_WAIT_MS = 50;

    private static final class Held<T> {
        final T item;
        /** {@link System#nanoTime()} after which the item no longer waits for the ids before it. */
        final long deadline;

        Held(T item, long deadline) {
            this.item = item;
            this.deadline = deadline;
        }
    }

    private final ToIntFunction<T> idOf;
    private final ToLongFunction<T> waitOf;
    private final Consumer<T> sink;
    private final ScheduledExecutorService timer;
    private final TreeMap<Integer, Held<T>> waiting = new TreeMap<>();
    private int next = 1;
    private long timerToken = 0;
    private ScheduledFuture<?> gapTimer = null;
    private long timerDeadline = 0;
    private long skippedGaps = 0;

    /** Every item waits the same time for a gap before it. */
    CallbackSequencer(ToIntFunction<T> idOf, Consumer<T> sink, ScheduledExecutorService timer, long gapTimeoutMs) {
        this(idOf, item -> gapTimeoutMs, sink, timer);
    }

    /** {@code waitOf}: how many milliseconds an item may wait for a gap before it. */
    CallbackSequencer(ToIntFunction<T> idOf, ToLongFunction<T> waitOf, Consumer<T> sink, ScheduledExecutorService timer) {
        this.idOf = idOf;
        this.waitOf = waitOf;
        this.sink = sink;
        this.timer = timer;
    }

    synchronized void offer(T item) {
        int id = idOf.applyAsInt(item);
        if (id <= 0 || id < next) {
            // unnumbered, or late after its gap was skipped: the outdated guard decides
            sink.accept(item);
            return;
        }
        if (id > next) {
            long waitMs = Math.max(0, waitOf.applyAsLong(item));
            waiting.put(id, new Held<>(item, System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(waitMs)));
            armGapTimer();
            return;
        }
        sink.accept(item);
        next = id + 1;
        releaseInOrder();
        armGapTimer();
    }

    /** New server session: its counter restarts at 1 and items of the old one are dropped. */
    synchronized void reset() {
        waiting.clear();
        next = 1;
        cancelGapTimer();
    }

    synchronized int pending() {
        return waiting.size();
    }

    /** Gaps given up on so far: mostly game updates the server dropped for a newer one. */
    synchronized long skippedGaps() {
        return skippedGaps;
    }

    private void releaseInOrder() {
        while (!waiting.isEmpty() && waiting.firstKey() == next) {
            sink.accept(waiting.pollFirstEntry().getValue().item);
            next++;
        }
    }

    /** Aims at the lowest held item: nothing behind it can go first. */
    private void armGapTimer() {
        if (waiting.isEmpty()) {
            cancelGapTimer();
            return;
        }
        long deadline = waiting.firstEntry().getValue().deadline;
        if (gapTimer != null && timerDeadline == deadline) {
            return;
        }
        cancelGapTimer();
        final long token = ++timerToken;
        timerDeadline = deadline;
        gapTimer = timer.schedule(() -> skipGaps(token),
                Math.max(0, deadline - System.nanoTime()), TimeUnit.NANOSECONDS);
    }

    private synchronized void skipGaps(long token) {
        // a timer cancelled while already waiting for the lock must not skip a newer gap
        if (token != timerToken || gapTimer == null) {
            return;
        }
        gapTimer = null;
        long now = System.nanoTime();
        // every held item whose own wait is over goes, in order; the first one still
        // waiting stops the rest, which may not overtake it
        while (!waiting.isEmpty() && waiting.firstEntry().getValue().deadline - now <= 0) {
            next = waiting.firstKey();
            skippedGaps++;
            releaseInOrder();
        }
        armGapTimer();
    }

    private void cancelGapTimer() {
        timerToken++;
        if (gapTimer != null) {
            gapTimer.cancel(false);
            gapTimer = null;
        }
    }
}
