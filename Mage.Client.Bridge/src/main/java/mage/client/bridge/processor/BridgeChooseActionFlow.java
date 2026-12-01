package mage.client.bridge.processor;

import mage.client.bridge.BridgeCardFormatter;
import mage.client.bridge.PendingAction;
import mage.client.bridge.tools.ChooseActionTool;
import mage.interfaces.callback.ClientCallbackMethod;
import mage.view.CardView;
import mage.view.CombatGroupView;
import mage.view.GameClientMessage;
import mage.view.PlayerView;

import java.io.Serializable;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;

public final class BridgeChooseActionFlow {
    private enum Phase {
        WAITING_FOR_ACTION,
        WAITING_FOR_BATCH_CALLBACK,
        WAITING_FOR_NEXT_DECISION
    }

    private enum BatchMode {
        NONE,
        ATTACKERS,
        BLOCKERS
    }

    private enum BatchPhase {
        NONE,
        ATTACKERS_WAITING_FOR_NEXT_SELECT,
        ATTACKERS_WAITING_FOR_SPECIAL_CONFIRM,
        BLOCKERS_WAITING_FOR_BLOCKER_SELECT,
        BLOCKERS_WAITING_FOR_TARGET_OR_SELECT
    }

    private final BridgeChooseActionFlowContext context;
    private final BridgeChooseActionInput input;
    private final CompletableFuture<ChooseActionTool.Result> result = new CompletableFuture<>();

    private Phase phase = Phase.WAITING_FOR_ACTION;
    private BatchMode batchMode = BatchMode.NONE;
    private BatchPhase batchPhase = BatchPhase.NONE;
    private PendingAction previousAction = null;
    private ChooseActionTool.Result partialResult = null;
    private List<UUID> possibleCombatants = Collections.emptyList();
    private List<BridgeChooseActionBlockerAssignment> blockerAssignments = Collections.emptyList();
    // attackers as given, each with the player, planeswalker or battle named for it ("p13:p1"), or null
    private List<AttackEntry> attackEntries = Collections.emptyList();
    // the last defender named or used in this batch: an attacker given without one attacks it too
    private String lastDefenderId = null;
    // entry whose defender question was just answered: asked again, the question goes to the model
    private int defenderAnsweredFor = -1;
    // told to the model with the next decision when the batch stopped before every attacker was declared
    private String batchNote = null;
    private final List<Map<String, Object>> batchDeclared = new ArrayList<>();
    private final List<Map<String, Object>> batchFailed = new ArrayList<>();
    private int batchIndex = 0;
    private boolean batchResultFinalized = false;
    private boolean undoingMovedBlock = false;
    // The last wait ended for table chat: a decision found now came while the model read it, unseen
    private boolean resumingAfterChat = false;
    // When this call began waiting with no decision for the model; 0 while there is one
    private long waitingSinceMs = 0;

    public BridgeChooseActionFlow(BridgeChooseActionFlowContext context, BridgeChooseActionInput input) {
        this.context = context;
        this.input = input;
    }

    public void start() {
        resumingAfterChat = context.consumeWaitCutForChat();
        advance();
    }

    public void advance() {
        if (result.isDone()) {
            return;
        }

        while (!result.isDone()) {
            switch (phase) {
                case WAITING_FOR_ACTION -> {
                    advanceWaitingForAction();
                }
                case WAITING_FOR_BATCH_CALLBACK -> {
                    advanceWaitingForBatchCallback();
                }
                case WAITING_FOR_NEXT_DECISION -> {
                    advanceWaitingForNextDecision();
                }
            }
            if (!result.isDone() && shouldPauseForFutureCallback()) {
                return;
            }
        }
    }

    public boolean isDone() {
        return result.isDone();
    }

    public ChooseActionTool.Result cancel() {
        if (result.isDone()) {
            return result.join();
        }
        ChooseActionTool.Result cancelled = context.cancelledChooseActionResult(previousAction, partialResult);
        result.complete(cancelled);
        return cancelled;
    }

    public ChooseActionTool.Result awaitResult() throws InterruptedException, ExecutionException {
        return result.get();
    }

    public void finish(ChooseActionTool.Result finalResult) {
        result.complete(finalResult);
    }

    public void fail(Throwable t) {
        result.completeExceptionally(t);
    }

    private void advanceWaitingForAction() {
        PendingAction action = context.currentDecisionAction();
        if (action == null) {
            if (context.requestCannotContinue()) {
                result.complete(context.noPendingActionResult());
            } else if (chatWaiting()) {
                result.complete(context.chatWakeChooseActionResult());
            }
            return;
        }
        waitingSinceMs = 0;

        if (resumingAfterChat) {
            // The input was not meant for this decision: the model has not seen it yet.
            result.complete(context.unseenDecisionChooseActionResult(action));
            return;
        }

        previousAction = action;
        if (tryStartBatchCombat(action)) {
            return;
        }

        BridgeChooseActionStartResult startResult = context.applyChooseAction(input, action);
        partialResult = startResult.result();
        if (!startResult.waitForNextDecision()) {
            result.complete(partialResult);
            return;
        }

        phase = Phase.WAITING_FOR_NEXT_DECISION;
    }

    private boolean tryStartBatchCombat(PendingAction action) {
        String combatType = context.detectCombatSelect(action);
        if (input.attackers() != null && input.attackers().length > 0 && "attackers".equals(combatType)) {
            startBatchAttackers(action);
            return true;
        }
        if (input.blockers() != null && input.blockers().length > 0 && "blockers".equals(combatType)) {
            startBatchBlockers(action);
            return true;
        }
        return false;
    }

    private void startBatchAttackers(PendingAction action) {
        List<AttackEntry> entries;
        try {
            entries = parseAttackEntries(input.attackers());
        } catch (IllegalArgumentException e) {
            result.complete(context.buildChooseActionError(
                new ChooseActionTool.Result(),
                "invalid_attackers",
                "Invalid attackers: " + e.getMessage() + ". Expected: [\"attacker\",...], [\"attacker:defender\",...] or [\"all\"]",
                false,
                action
            ));
            return;
        }

        initializeBatchResult(action, "batch_attack");
        batchMode = BatchMode.ATTACKERS;
        batchPhase = BatchPhase.NONE;
        attackEntries = entries;
        possibleCombatants = extractUuidOptionList(action, "possibleAttackers");

        if (attackEntries.size() == 1 && "all".equals(attackEntries.get(0).attacker())) {
            if (possibleCombatants.size() == 1) {
                batchDeclared.add(Map.of("id", "all"));
                batchIndex = attackEntries.size();
                context.clearPendingActionIfCurrent(action);
                context.sendUuidOrDie(action.gameId(), possibleCombatants.get(0), "batchAttack:all_single");
                batchPhase = BatchPhase.ATTACKERS_WAITING_FOR_NEXT_SELECT;
                phase = Phase.WAITING_FOR_BATCH_CALLBACK;
                return;
            }
            batchDeclared.add(Map.of("id", "all"));
            context.clearPendingActionIfCurrent(action);
            context.sendStringOrDie(action.gameId(), "special", "batchAttack:all");
            batchPhase = BatchPhase.ATTACKERS_WAITING_FOR_SPECIAL_CONFIRM;
            phase = Phase.WAITING_FOR_BATCH_CALLBACK;
            return;
        }

        advanceBatchAttackers(action);
    }

    private void startBatchBlockers(PendingAction action) {
        List<BridgeChooseActionBlockerAssignment> assignments;
        try {
            assignments = parseBlockerAssignments(input.blockers());
        } catch (IllegalArgumentException e) {
            result.complete(context.buildChooseActionError(
                new ChooseActionTool.Result(),
                "invalid_blockers",
                "Invalid blockers: " + e.getMessage() + ". Expected: [\"blocker:attacker\",...]",
                false,
                action
            ));
            return;
        }

        initializeBatchResult(action, "batch_block");
        batchMode = BatchMode.BLOCKERS;
        batchPhase = BatchPhase.BLOCKERS_WAITING_FOR_BLOCKER_SELECT;
        blockerAssignments = assignments;
        possibleCombatants = extractUuidOptionList(action, "possibleBlockers");

        advanceBatchBlockers(action);
    }

    private void advanceWaitingForBatchCallback() {
        PendingAction action = context.currentPendingAction();
        if (action == null) {
            if (context.requestCannotContinue()) {
                finalizeBatchResult(true);
                context.finishBatchChooseActionWithoutNextDecision(partialResult);
                result.complete(partialResult);
            }
            return;
        }

        if (batchMode == BatchMode.ATTACKERS) {
            advanceBatchAttackers(action);
            return;
        }
        if (batchMode == BatchMode.BLOCKERS) {
            advanceBatchBlockers(action);
        }
    }

    private void advanceWaitingForNextDecision() {
        PendingAction nextAction = context.currentDecisionAction();
        if (nextAction != null) {
            if (batchMode == BatchMode.NONE) {
                context.finishChooseActionWithNextDecision(partialResult, previousAction, nextAction);
            } else {
                context.finishBatchChooseActionWithNextDecision(partialResult, nextAction);
                if (batchNote != null) {
                    partialResult.note = partialResult.note == null ? batchNote : batchNote + " " + partialResult.note;
                }
            }
            result.complete(partialResult);
            return;
        }

        if (context.requestCannotContinue()) {
            if (batchMode == BatchMode.NONE) {
                context.finishChooseActionWithoutNextDecision(partialResult, previousAction);
            } else {
                context.finishBatchChooseActionWithoutNextDecision(partialResult);
            }
            result.complete(partialResult);
            return;
        }

        if (chatWaiting()) {
            // The choice is made and others are playing: let the model read the chat now.
            context.finishChooseActionForChat(partialResult, previousAction, batchMode != BatchMode.NONE);
            result.complete(partialResult);
        }
    }

    /** Called while there is no decision for the model; true once chat should end the wait. */
    private boolean chatWaiting() {
        if (waitingSinceMs == 0) {
            waitingSinceMs = System.currentTimeMillis();
        }
        return context.chatWaiting(waitingSinceMs);
    }

    private void advanceBatchAttackers(PendingAction action) {
        if (batchPhase == BatchPhase.ATTACKERS_WAITING_FOR_SPECIAL_CONFIRM) {
            if (action.method() == ClientCallbackMethod.GAME_TARGET) {
                // "All attack" with more than one player, planeswalker or battle: the engine asks which one
                answerDefenderPrompt(action, 0);
                return;
            }
            if (!isAttackersCombatSelect(action)) {
                transitionBatchToNextDecision(false);
                return;
            }
            context.clearPendingActionIfCurrent(action);
            context.sendBooleanOrDie(action.gameId(), true, "batchAttack:confirm_all");
            transitionBatchToNextDecision(false);
            return;
        }

        if (batchPhase == BatchPhase.ATTACKERS_WAITING_FOR_NEXT_SELECT
            && action.method() == ClientCallbackMethod.GAME_TARGET && batchIndex > 0) {
            // the attacker just chosen can attack more than one player, planeswalker or battle (HumanPlayer.selectDefender)
            answerDefenderPrompt(action, batchIndex - 1);
            return;
        }

        if (batchPhase == BatchPhase.ATTACKERS_WAITING_FOR_NEXT_SELECT && !isAttackersCombatSelect(action)) {
            transitionBatchToNextDecision(false);
            return;
        }

        if (action.method() != ClientCallbackMethod.GAME_SELECT) {
            transitionBatchToNextDecision(true);
            return;
        }

        possibleCombatants = extractUuidOptionList(action, "possibleAttackers");
        while (batchIndex < attackEntries.size()) {
            String shortId = attackEntries.get(batchIndex).attacker();
            UUID attackerUuid = resolveCombatant(shortId, "not a valid attacker");
            if (attackerUuid == null) {
                batchIndex++;
                continue;
            }

            context.clearPendingActionIfCurrent(action);
            context.sendUuidOrDie(action.gameId(), attackerUuid, "batchAttack:declare_attacker");
            batchDeclared.add(Map.of("id", shortId));
            batchIndex++;
            batchPhase = BatchPhase.ATTACKERS_WAITING_FOR_NEXT_SELECT;
            phase = Phase.WAITING_FOR_BATCH_CALLBACK;
            return;
        }

        context.clearPendingActionIfCurrent(action);
        context.sendBooleanOrDie(action.gameId(), true, "batchAttack:confirm");
        transitionBatchToNextDecision(false);
    }

    /**
     * Answers the engine's "which player, planeswalker or battle?" for the attacker of entry entryIndex with the
     * defender named for it, else the one named or used before it in this batch. Without one it can attack, the
     * question goes to the model, with a note on how to finish the attack.
     */
    private void answerDefenderPrompt(PendingAction action, int entryIndex) {
        AttackEntry entry = attackEntries.get(entryIndex);
        String defenderId = entry.defender() != null ? entry.defender() : lastDefenderId;
        UUID defenderUuid = defenderId == null ? null : tryResolveShortId(defenderId);
        Set<UUID> canAttack = context.validTargets(action);
        boolean usable = defenderUuid != null && canAttack != null && canAttack.contains(defenderUuid);
        if (usable && defenderAnsweredFor != entryIndex) {
            defenderAnsweredFor = entryIndex;
            lastDefenderId = defenderId;
            noteDefender(entry.attacker(), defenderId);
            context.clearPendingActionIfCurrent(action);
            context.sendUuidOrDie(action.gameId(), defenderUuid, "batchAttack:select_defender");
            phase = Phase.WAITING_FOR_BATCH_CALLBACK;
            return;
        }
        batchNote = defenderNote(entry.attacker(), usable ? null : defenderId);
        transitionBatchToNextDecision(false);
    }

    private void noteDefender(String attackerId, String defenderId) {
        for (int i = batchDeclared.size() - 1; i >= 0; i--) {
            if (attackerId.equals(batchDeclared.get(i).get("id"))) {
                batchDeclared.set(i, Map.of("id", attackerId, "attacks", defenderId));
                return;
            }
        }
    }

    private String defenderNote(String attackerId, String refusedDefenderId) {
        boolean all = "all".equals(attackerId);
        var note = new StringBuilder("Choose what ")
            .append(all ? "your attackers attack" : attackerId + " attacks")
            .append(" (choice=<id> of a player, planeswalker or battle).");
        if (refusedDefenderId != null) {
            note.append(' ').append(all ? "They" : "It").append(" can't attack ").append(refusedDefenderId).append('.');
        }
        var notDeclared = new ArrayList<String>();
        for (int i = all ? attackEntries.size() : batchIndex; i < attackEntries.size(); i++) {
            notDeclared.add(attackEntries.get(i).attacker());
        }
        if (notDeclared.isEmpty()) {
            note.append(" Then confirm the attack with choice=yes.");
        } else {
            note.append(" Not declared yet: ").append(String.join(", ", notDeclared))
                .append(". Then declare them with attackers=\"")
                .append(String.join(",", notDeclared.stream().map(id -> id + ":<id>").toList()))
                .append("\", which also confirms the attack.");
        }
        note.append(" Name what each attacks (\"attacker:defender\") to declare them all in one call.");
        return note.toString();
    }

    private boolean isAttackersCombatSelect(PendingAction action) {
        if (action.method() != ClientCallbackMethod.GAME_SELECT) {
            return false;
        }
        if ("attackers".equals(context.detectCombatSelect(action))) {
            return true;
        }
        String message = action.message();
        return message != null && message.toLowerCase(Locale.ROOT).contains("attack");
    }

    private void advanceBatchBlockers(PendingAction action) {
        while (true) {
            if (batchPhase == BatchPhase.BLOCKERS_WAITING_FOR_BLOCKER_SELECT) {
                if (action.method() != ClientCallbackMethod.GAME_SELECT) {
                    transitionBatchToNextDecision(true);
                    return;
                }

                possibleCombatants = extractUuidOptionList(action, "possibleBlockers");
                while (batchIndex < blockerAssignments.size()) {
                    BridgeChooseActionBlockerAssignment assignment = blockerAssignments.get(batchIndex);
                    UUID blockerUuid = resolveCombatant(assignment.id(), "not a valid blocker");
                    if (blockerUuid == null) {
                        batchIndex++;
                        continue;
                    }

                    context.clearPendingActionIfCurrent(action);
                    context.sendUuidOrDie(action.gameId(), blockerUuid, "batchBlock:declare_blocker");
                    batchPhase = BatchPhase.BLOCKERS_WAITING_FOR_TARGET_OR_SELECT;
                    phase = Phase.WAITING_FOR_BATCH_CALLBACK;
                    return;
                }

                context.clearPendingActionIfCurrent(action);
                context.sendBooleanOrDie(action.gameId(), true, "batchBlock:confirm");
                transitionBatchToNextDecision(false);
                return;
            }

            if (batchPhase != BatchPhase.BLOCKERS_WAITING_FOR_TARGET_OR_SELECT) {
                throw new IllegalStateException("Unexpected blocker batch phase: " + batchPhase);
            }

            BridgeChooseActionBlockerAssignment assignment = blockerAssignments.get(batchIndex);
            if (action.method() == ClientCallbackMethod.GAME_TARGET && undoingMovedBlock) {
                // taking the block back asked for an attacker after all: leave it as the engine made it
                undoingMovedBlock = false;
                context.clearPendingActionIfCurrent(action);
                context.sendBooleanOrDie(action.gameId(), false, "batchBlock:cancel_undo");
                batchIndex++;
                batchPhase = BatchPhase.BLOCKERS_WAITING_FOR_BLOCKER_SELECT;
                phase = Phase.WAITING_FOR_BATCH_CALLBACK;
                return;
            }
            if (action.method() == ClientCallbackMethod.GAME_TARGET) {
                if (!handleBatchBlockerTarget(action, assignment)) {
                    phase = Phase.WAITING_FOR_BATCH_CALLBACK;
                    return;
                }
                continue;
            }

            if (action.method() == ClientCallbackMethod.GAME_SELECT) {
                if (undoingMovedBlock) {
                    // the moved block was taken back; its failure is already recorded
                    undoingMovedBlock = false;
                } else if (takeBackMovedBlock(action, assignment)) {
                    return;
                } else {
                    batchDeclared.add(Map.of("id", assignment.id(), "blocks", assignment.blocks()));
                }
                batchIndex++;
                batchPhase = BatchPhase.BLOCKERS_WAITING_FOR_BLOCKER_SELECT;
                phase = Phase.WAITING_FOR_BATCH_CALLBACK;
                continue;
            }

            transitionBatchToNextDecision(true);
            return;
        }
    }

    private boolean handleBatchBlockerTarget(PendingAction action, BridgeChooseActionBlockerAssignment assignment) {
        UUID attackerUuid;
        try {
            attackerUuid = context.resolveShortId(assignment.blocks());
        } catch (IllegalArgumentException e) {
            batchFailed.add(Map.of("id", assignment.id(), "reason", "unknown attacker ID: " + assignment.blocks()));
            context.clearPendingActionIfCurrent(action);
            context.sendBooleanOrDie(action.gameId(), false, "batchBlock:cancel_unknown_attacker");
            batchIndex++;
            batchPhase = BatchPhase.BLOCKERS_WAITING_FOR_BLOCKER_SELECT;
            return false;
        }

        Set<UUID> validTargets = context.validTargets(action);
        if (validTargets == null || !validTargets.contains(attackerUuid)) {
            String canBlock = validTargets == null ? "" : attackerNames(action, validTargets);
            String why = whyItCantBlock(action, assignment.id(), attackerUuid);
            String alternatives = !canBlock.isEmpty() ? " (it can block: " + canBlock + ")"
                : validTargets != null && validTargets.isEmpty() ? " (it can't block any of the attackers)" : "";
            batchFailed.add(Map.of("id", assignment.id(), "reason",
                "attacker " + assignment.blocks() + " is not a valid block target"
                    + (why == null ? "" : ": " + why) + alternatives));
            context.clearPendingActionIfCurrent(action);
            context.sendBooleanOrDie(action.gameId(), false, "batchBlock:cancel_invalid_target");
            batchIndex++;
            batchPhase = BatchPhase.BLOCKERS_WAITING_FOR_BLOCKER_SELECT;
            return false;
        }

        context.clearPendingActionIfCurrent(action);
        context.sendUuidOrDie(action.gameId(), attackerUuid, "batchBlock:select_attacker");
        batchDeclared.add(Map.of("id", assignment.id(), "blocks", assignment.blocks()));
        batchIndex++;
        batchPhase = BatchPhase.BLOCKERS_WAITING_FOR_BLOCKER_SELECT;
        return false;
    }

    /**
     * A blocker that can block only one of the attackers is put on it by the engine without asking
     * (HumanPlayer.selectCombatGroup), whatever attacker the model named. Such a block is taken
     * back, by choosing the blocker again, and reported as failed with the attacker it could block.
     */
    private boolean takeBackMovedBlock(PendingAction action, BridgeChooseActionBlockerAssignment assignment) {
        UUID blockerUuid = tryResolveShortId(assignment.id());
        UUID wantedUuid = tryResolveShortId(assignment.blocks());
        if (blockerUuid == null || wantedUuid == null) {
            return false;
        }
        List<CombatGroupView> blocked = groupsBlockedBy(action, blockerUuid);
        if (blocked.isEmpty() || blocked.stream().anyMatch(group -> group.getAttackers().containsKey(wantedUuid))) {
            return false;
        }
        String why = whyItCantBlock(action, assignment.id(), wantedUuid);
        batchFailed.add(Map.of("id", assignment.id(), "reason",
            "it can only block " + String.join(", ", attackerNamesOf(blocked.get(0)))
                + ", not " + assignment.blocks() + (why == null ? "" : " (" + why + ")")
                + ", so no block was declared for it"));
        undoingMovedBlock = true;
        context.clearPendingActionIfCurrent(action);
        context.sendUuidOrDie(action.gameId(), blockerUuid, "batchBlock:take_back_moved_block");
        phase = Phase.WAITING_FOR_BATCH_CALLBACK;
        return true;
    }

    private UUID tryResolveShortId(String shortId) {
        try {
            return context.resolveShortId(shortId);
        } catch (IllegalArgumentException e) {
            return null;
        }
    }

    private static List<CombatGroupView> combatOf(PendingAction action) {
        if (!(action.data() instanceof GameClientMessage message) || message.getGameView() == null
            || message.getGameView().getCombat() == null) {
            return Collections.emptyList();
        }
        return message.getGameView().getCombat();
    }

    private static List<CombatGroupView> groupsBlockedBy(PendingAction action, UUID blockerId) {
        var groups = new ArrayList<CombatGroupView>();
        for (CombatGroupView group : combatOf(action)) {
            if (group.getBlockers() != null && group.getBlockers().containsKey(blockerId)
                && group.getAttackers() != null) {
                groups.add(group);
            }
        }
        return groups;
    }

    /**
     * What keeps a blocker off an attacker (flying against no flying or reach, shadow, landwalk...), from the
     * creatures' keywords, or null when they don't say. The engine only lists the attackers it may block.
     */
    private String whyItCantBlock(PendingAction action, String blockerShortId, UUID attackerId) {
        UUID blockerId = tryResolveShortId(blockerShortId);
        CardView attacker = attackerOf(action, attackerId);
        return BridgeCardFormatter.blockRefusalReason(
            attacker != null ? attacker : permanentOf(action, attackerId),
            blockerId == null ? null : permanentOf(action, blockerId));
    }

    private static CardView attackerOf(PendingAction action, UUID attackerId) {
        for (CombatGroupView group : combatOf(action)) {
            if (group.getAttackers() != null && group.getAttackers().get(attackerId) != null) {
                return group.getAttackers().get(attackerId);
            }
        }
        return null;
    }

    private static CardView permanentOf(PendingAction action, UUID permanentId) {
        if (!(action.data() instanceof GameClientMessage message) || message.getGameView() == null
            || message.getGameView().getPlayers() == null) {
            return null;
        }
        for (PlayerView player : message.getGameView().getPlayers()) {
            if (player.getBattlefield() != null && player.getBattlefield().get(permanentId) != null) {
                return player.getBattlefield().get(permanentId);
            }
        }
        return null;
    }

    private static List<String> attackerNamesOf(CombatGroupView group) {
        var names = new ArrayList<String>();
        for (CardView attacker : group.getAttackers().values()) {
            names.add(attacker.getName());
        }
        return names;
    }

    private static String attackerNames(PendingAction action, Set<UUID> attackerIds) {
        var names = new ArrayList<String>();
        for (CombatGroupView group : combatOf(action)) {
            if (group.getAttackers() == null) {
                continue;
            }
            for (Map.Entry<UUID, CardView> attacker : group.getAttackers().entrySet()) {
                if (attackerIds.contains(attacker.getKey())) {
                    names.add(attacker.getValue().getName());
                }
            }
        }
        return String.join(", ", names);
    }

    private void transitionBatchToNextDecision(boolean interrupted) {
        finalizeBatchResult(interrupted);
        phase = Phase.WAITING_FOR_NEXT_DECISION;
        batchPhase = BatchPhase.NONE;
    }

    private void initializeBatchResult(PendingAction action, String actionTaken) {
        partialResult = new ChooseActionTool.Result();
        partialResult.game_seq = action.gameSeq();
        partialResult.action_taken = actionTaken;
        batchDeclared.clear();
        batchFailed.clear();
        batchIndex = 0;
        batchResultFinalized = false;
        undoingMovedBlock = false;
        lastDefenderId = null;
        defenderAnsweredFor = -1;
        batchNote = null;
    }

    private void finalizeBatchResult(boolean interrupted) {
        if (batchResultFinalized) {
            return;
        }
        partialResult.success = !interrupted && batchFailed.isEmpty();
        if (interrupted) {
            partialResult.interrupted = true;
        }
        partialResult.declared = new ArrayList<>(batchDeclared);
        if (!batchFailed.isEmpty()) {
            partialResult.failed = new ArrayList<>(batchFailed);
            partialResult.error = batchFailedMessage();
            partialResult.error_code = "batch_failed";
            partialResult.retryable = true;
        }
        batchResultFinalized = true;
    }

    private UUID resolveCombatant(String shortId, String invalidReason) {
        UUID combatantUuid;
        try {
            combatantUuid = context.resolveShortId(shortId);
        } catch (IllegalArgumentException e) {
            batchFailed.add(Map.of("id", shortId, "reason", "unknown short ID"));
            return null;
        }

        if (possibleCombatants == null || !possibleCombatants.contains(combatantUuid)) {
            batchFailed.add(Map.of("id", shortId, "reason", invalidReason));
            return null;
        }

        return combatantUuid;
    }

    @SuppressWarnings("unchecked")
    private static List<UUID> extractUuidOptionList(PendingAction action, String key) {
        if (!(action.data() instanceof GameClientMessage message)) {
            return Collections.emptyList();
        }

        Map<String, Serializable> options = message.getOptions();
        if (options == null) {
            return Collections.emptyList();
        }

        Object raw = options.get(key);
        if (!(raw instanceof List<?> rawList)) {
            return Collections.emptyList();
        }
        return (List<UUID>) rawList;
    }

    /** An attacker as the model gave it, with the player, planeswalker or battle it attacks, or null. */
    private record AttackEntry(String attacker, String defender) {
    }

    private static List<AttackEntry> parseAttackEntries(String[] arr) {
        var entries = new ArrayList<AttackEntry>();
        for (int i = 0; i < arr.length; i++) {
            String entry = arr[i];
            int colonIdx = entry.indexOf(':');
            String attackerId = (colonIdx < 0 ? entry : entry.substring(0, colonIdx)).trim();
            String defenderId = colonIdx < 0 ? "" : entry.substring(colonIdx + 1).trim();
            if (attackerId.isEmpty()) {
                throw new IllegalArgumentException("attackers entry " + i + " has no attacker id: " + entry);
            }
            entries.add(new AttackEntry(attackerId, defenderId.isEmpty() ? null : defenderId));
        }
        return entries;
    }

    private static List<BridgeChooseActionBlockerAssignment> parseBlockerAssignments(String[] arr) {
        var assignments = new ArrayList<BridgeChooseActionBlockerAssignment>();
        for (int i = 0; i < arr.length; i++) {
            String entry = arr[i];
            int colonIdx = entry.indexOf(':');
            if (colonIdx < 0) {
                throw new IllegalArgumentException("blockers entry " + i + " must be \"blocker:attacker\", got: " + entry);
            }
            String blockerId = entry.substring(0, colonIdx);
            String attackerId = entry.substring(colonIdx + 1);
            if (blockerId.isEmpty() || attackerId.isEmpty()) {
                throw new IllegalArgumentException("blockers entry " + i + " has empty id in: " + entry);
            }
            assignments.add(new BridgeChooseActionBlockerAssignment(blockerId, attackerId));
        }
        return assignments;
    }

    private String batchFailedMessage() {
        var sb = new StringBuilder();
        for (Map<String, Object> entry : batchFailed) {
            if (sb.length() > 0) {
                sb.append("; ");
            }
            sb.append(entry.get("id")).append(": ").append(entry.get("reason"));
        }
        return sb.toString();
    }

    private boolean shouldPauseForFutureCallback() {
        return switch (phase) {
            case WAITING_FOR_ACTION, WAITING_FOR_NEXT_DECISION -> context.currentDecisionAction() == null;
            case WAITING_FOR_BATCH_CALLBACK -> context.currentPendingAction() == null;
        };
    }
}
