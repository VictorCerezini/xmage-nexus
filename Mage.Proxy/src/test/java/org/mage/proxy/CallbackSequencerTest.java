package org.mage.proxy;

import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

import java.util.Arrays;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

class CallbackSequencerTest {

    private final ScheduledExecutorService timer = Executors.newSingleThreadScheduledExecutor();
    private final List<Integer> delivered = new CopyOnWriteArrayList<>();

    @AfterEach
    void stop() {
        timer.shutdownNow();
    }

    private CallbackSequencer<Integer> sequencer(long gapTimeoutMs) {
        return new CallbackSequencer<>(i -> i, delivered::add, timer, gapTimeoutMs);
    }

    private void awaitDelivered(int count) throws InterruptedException {
        long deadline = System.currentTimeMillis() + 5000;
        while (delivered.size() < count && System.currentTimeMillis() < deadline) {
            Thread.sleep(5);
        }
    }

    @Test
    void inOrderCallbacksPassStraightThrough() {
        CallbackSequencer<Integer> seq = sequencer(10_000);
        for (int i = 1; i <= 5; i++) {
            seq.offer(i);
        }
        assertEquals(Arrays.asList(1, 2, 3, 4, 5), delivered);
        assertEquals(0, seq.pending());
    }

    @Test
    void reconnectRestoreIsReleasedInServerOrder() {
        // the order the proxy log showed on a reconnect: the re-asked GAME_SELECT (5)
        // overtook JOINED_TABLE (2), START_GAME (3) and GAME_INIT (4)
        CallbackSequencer<Integer> seq = sequencer(10_000);
        seq.offer(1);
        seq.offer(5);
        seq.offer(6);
        assertEquals(Arrays.asList(1), delivered);
        seq.offer(2);
        seq.offer(3);
        seq.offer(4);
        assertEquals(Arrays.asList(1, 2, 3, 4, 5, 6), delivered);
        assertEquals(0, seq.pending());
    }

    @Test
    void aGapThatIsNeverFilledIsSkippedAfterTheTimeout() throws Exception {
        CallbackSequencer<Integer> seq = sequencer(50);
        seq.offer(1);
        seq.offer(3);
        seq.offer(4);
        assertEquals(Arrays.asList(1), delivered);
        awaitDelivered(3);
        assertEquals(Arrays.asList(1, 3, 4), delivered);
        seq.offer(5);
        assertEquals(Arrays.asList(1, 3, 4, 5), delivered);
    }

    @Test
    void aLateCallbackAfterItsGapWasSkippedIsStillDelivered() throws Exception {
        CallbackSequencer<Integer> seq = sequencer(50);
        seq.offer(2);
        awaitDelivered(1);
        seq.offer(1);
        assertEquals(Arrays.asList(2, 1), delivered);
    }

    @Test
    void unnumberedCallbacksAreNeverHeld() {
        CallbackSequencer<Integer> seq = sequencer(10_000);
        seq.offer(3);
        seq.offer(0);
        assertEquals(Arrays.asList(0), delivered);
    }

    @Test
    void resetDropsTheOldSessionAndRestartsAtOne() throws Exception {
        CallbackSequencer<Integer> seq = sequencer(50);
        seq.offer(1);
        seq.offer(2);
        seq.offer(900);
        seq.reset();
        assertEquals(0, seq.pending());
        seq.offer(1);
        seq.offer(2);
        Thread.sleep(150);
        assertEquals(Arrays.asList(1, 2, 1, 2), delivered);
    }

    @Test
    void aSecondGapGetsItsOwnFullTimeout() throws Exception {
        CallbackSequencer<Integer> seq = sequencer(300);
        seq.offer(1);
        seq.offer(3);
        Thread.sleep(200);
        seq.offer(2);
        seq.offer(5);
        assertEquals(Arrays.asList(1, 2, 3), delivered);
        Thread.sleep(150);
        assertEquals(Arrays.asList(1, 2, 3), delivered, "the new gap must not inherit the old timer");
        awaitDelivered(4);
        assertTrue(delivered.contains(5));
    }

    @Test
    void severalGapsInARowDoNotAddUpTheirWaits() throws Exception {
        // dropped game updates leave one gap after the other; each item waits from its own
        // arrival, so the last one goes after one wait, not after one wait per gap
        CallbackSequencer<Integer> seq = sequencer(200);
        seq.offer(1);
        long start = System.nanoTime();
        seq.offer(3);
        seq.offer(5);
        seq.offer(7);
        awaitDelivered(4);
        long tookMs = (System.nanoTime() - start) / 1_000_000;
        assertEquals(Arrays.asList(1, 3, 5, 7), delivered);
        assertTrue(tookMs < 400, "three gaps took " + tookMs + " ms, one wait is 200 ms");
        assertEquals(3, seq.skippedGaps());
    }

    @Test
    void eachItemWaitsItsOwnTime() throws Exception {
        // 6 may wait 10 s, the rest 30 ms
        CallbackSequencer<Integer> seq = new CallbackSequencer<>(i -> i, i -> i == 6 ? 10_000 : 30, delivered::add, timer);
        seq.offer(1);
        seq.offer(3);
        awaitDelivered(2);
        assertEquals(Arrays.asList(1, 3), delivered);
        seq.offer(6);
        Thread.sleep(150);
        assertEquals(Arrays.asList(1, 3), delivered, "an item with a long wait is still held");
        seq.offer(4);
        seq.offer(5);
        assertEquals(Arrays.asList(1, 3, 4, 5, 6), delivered);
    }

    @Test
    void anItemNeverOvertakesAnEarlierOneThatStillWaits() throws Exception {
        // 3 waits long, 5 short: 5 may not go before 3, whatever its own wait
        CallbackSequencer<Integer> seq = new CallbackSequencer<>(i -> i, i -> i == 3 ? 10_000 : 30, delivered::add, timer);
        seq.offer(1);
        seq.offer(3);
        seq.offer(5);
        Thread.sleep(150);
        assertEquals(Arrays.asList(1), delivered);
        seq.offer(2);
        assertEquals(Arrays.asList(1, 2, 3), delivered);
        // 5 waited past its own 30 ms already, so it goes as soon as 3 did
        awaitDelivered(4);
        assertEquals(Arrays.asList(1, 2, 3, 5), delivered);
    }

    @Test
    void anEarlierItemArrivingLaterIsWaitedForInOrder() throws Exception {
        // 9 is held first; then 7 arrives with its own gap before it: 7 goes first, then 9
        CallbackSequencer<Integer> seq = new CallbackSequencer<>(i -> i, i -> i == 9 ? 30 : 120, delivered::add, timer);
        seq.offer(1);
        seq.offer(9);
        seq.offer(7);
        Thread.sleep(70);
        assertEquals(Arrays.asList(1), delivered, "9 may not overtake 7, which still waits");
        awaitDelivered(3);
        assertEquals(Arrays.asList(1, 7, 9), delivered);
    }
}
