package org.mage.proxy;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import mage.interfaces.callback.ClientCallback;
import mage.interfaces.callback.ClientCallbackMethod;
import org.junit.jupiter.api.Test;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.UUID;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.function.Predicate;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

class CallbackEventsTest {

    private static class Titled {
        String title = "Table";
        String message = "Wrong password";
    }

    private static class Unlabelled {
        String header = "Join";
        String detail = "Table is full";
    }

    @Test
    void anErrorListJoinsItsLines() {
        Object data = new ArrayList<>(Arrays.asList("Error while connecting to server", "Wrong password"));
        assertEquals("Error while connecting to server\nWrong password", CallbackEvents.userMessageText(data));
    }

    @Test
    void anObjectGivesItsMessageField() {
        assertEquals("Wrong password", CallbackEvents.userMessageText(new Titled()));
    }

    @Test
    void anObjectWithoutAMessageFieldGivesTheFieldThatReadsLikeARejection() {
        assertEquals("Table is full", CallbackEvents.userMessageText(new Unlabelled()));
    }

    @Test
    void noDataGivesNoText() {
        assertNull(CallbackEvents.userMessageText(null));
        assertNull(CallbackEvents.userMessageText(new ArrayList<String>()));
    }

    @Test
    void classifiesGameCallbacks() {
        assertTrue(CallbackEvents.isGameRelated(ClientCallbackMethod.START_GAME));
        assertTrue(CallbackEvents.isGameRelated(ClientCallbackMethod.GAME_TARGET));
        assertFalse(CallbackEvents.isGameRelated(ClientCallbackMethod.CHATMESSAGE));
        assertTrue(CallbackEvents.isGamePrompt(ClientCallbackMethod.GAME_SELECT));
        assertFalse(CallbackEvents.isGamePrompt(ClientCallbackMethod.GAME_UPDATE));
        assertTrue(CallbackEvents.isGameUpdate(ClientCallbackMethod.GAME_UPDATE_AND_INFORM));
        assertTrue(CallbackEvents.opensGame(ClientCallbackMethod.GAME_INIT));
        assertTrue(CallbackEvents.endsGame(ClientCallbackMethod.END_GAME_INFO));
    }

    @Test
    void anEventFrameCarriesMethodIdAndObject() {
        UUID game = UUID.randomUUID();
        ClientCallback cb = new ClientCallback(ClientCallbackMethod.GAME_UPDATE, game);
        cb.setMessageId(7);
        JsonObject ev = JsonParser.parseString(CallbackEvents.toEventJson(cb)).getAsJsonObject();
        assertEquals("event", ev.get("type").getAsString());
        assertEquals("GAME_UPDATE", ev.get("method").getAsString());
        assertEquals(7, ev.get("messageId").getAsInt());
        assertEquals(game.toString(), ev.get("objectId").getAsString());
        assertFalse(ev.has("data"));
    }

    private static ClientCallback numbered(ClientCallbackMethod method, UUID objectId, int id) {
        ClientCallback cb = new ClientCallback(method, objectId);
        cb.setMessageId(id);
        return cb;
    }

    @Test
    void promptsUpdatesAndChatOfAKnownGameWaitOnlyBriefly() {
        UUID game = UUID.randomUUID();
        Predicate<UUID> known = game::equals;
        for (ClientCallbackMethod m : new ClientCallbackMethod[]{ClientCallbackMethod.GAME_SELECT,
                ClientCallbackMethod.GAME_TARGET, ClientCallbackMethod.GAME_UPDATE,
                ClientCallbackMethod.GAME_UPDATE_AND_INFORM}) {
            assertEquals(CallbackSequencer.SHORT_GAP_WAIT_MS, CallbackEvents.gapWaitMs(numbered(m, game, 9), known), m.name());
        }
        assertEquals(CallbackSequencer.SHORT_GAP_WAIT_MS,
                CallbackEvents.gapWaitMs(numbered(ClientCallbackMethod.CHATMESSAGE, UUID.randomUUID(), 9), known));
    }

    @Test
    void openingEventsAndUnknownGamesKeepTheLongWait() {
        UUID game = UUID.randomUUID();
        Predicate<UUID> known = game::equals;
        // the reconnect restore: the re-asked prompt of a game the new session doesn't know yet
        assertEquals(CallbackSequencer.GAP_TIMEOUT_MS,
                CallbackEvents.gapWaitMs(numbered(ClientCallbackMethod.GAME_SELECT, UUID.randomUUID(), 9), known));
        for (ClientCallbackMethod m : new ClientCallbackMethod[]{ClientCallbackMethod.START_GAME,
                ClientCallbackMethod.GAME_INIT, ClientCallbackMethod.JOINED_TABLE, ClientCallbackMethod.GAME_OVER}) {
            assertEquals(CallbackSequencer.GAP_TIMEOUT_MS, CallbackEvents.gapWaitMs(numbered(m, game, 9), known), m.name());
        }
    }

    @Test
    void aPromptBehindDroppedUpdatesReachesThePlayerAtOnce() throws Exception {
        // a spell goes on the stack: the game log line (1), updates the server dropped for newer
        // ones (2, 4), the updates it kept (3, 5) and the priority prompt (6), sent ahead of them
        UUID game = UUID.randomUUID();
        List<Integer> delivered = new CopyOnWriteArrayList<>();
        ScheduledExecutorService timer = Executors.newSingleThreadScheduledExecutor();
        try {
            CallbackSequencer<ClientCallback> seq = new CallbackSequencer<>(ClientCallback::getMessageId,
                    cb -> CallbackEvents.gapWaitMs(cb, game::equals), cb -> delivered.add(cb.getMessageId()), timer);
            long start = System.nanoTime();
            seq.offer(numbered(ClientCallbackMethod.CHATMESSAGE, UUID.randomUUID(), 1));
            seq.offer(numbered(ClientCallbackMethod.GAME_SELECT, game, 6));
            seq.offer(numbered(ClientCallbackMethod.GAME_UPDATE_AND_INFORM, game, 3));
            seq.offer(numbered(ClientCallbackMethod.GAME_UPDATE, game, 5));
            long deadline = System.currentTimeMillis() + 5000;
            while (delivered.size() < 4 && System.currentTimeMillis() < deadline) {
                Thread.sleep(2);
            }
            long tookMs = (System.nanoTime() - start) / 1_000_000;
            assertEquals(Arrays.asList(1, 3, 5, 6), delivered);
            // it used to sit out 400 ms per gap: 800 ms here
            assertTrue(tookMs < 300, "the prompt took " + tookMs + " ms");
        } finally {
            timer.shutdownNow();
        }
    }
}
