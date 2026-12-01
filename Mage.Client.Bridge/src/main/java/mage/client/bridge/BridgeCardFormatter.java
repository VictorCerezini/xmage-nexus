package mage.client.bridge;

import mage.view.AbilityView;
import mage.view.CardView;
import mage.view.CardsView;
import mage.view.GameView;
import mage.view.PermanentView;
import mage.view.PlayerView;
import mage.view.StackAbilityView;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.regex.Pattern;

public final class BridgeCardFormatter {

    /** Keywords that decide what can be targeted, destroyed, blocked or killed in combat. */
    private static final Set<String> KEYWORDS = Set.of(
        "flying", "reach", "indestructible", "hexproof", "shroud", "deathtouch", "first strike",
        "double strike", "trample", "trample over planeswalkers", "menace", "lifelink", "vigilance",
        "defender", "fear", "intimidate", "shadow", "horsemanship", "skulk", "flanking", "infect", "wither"
    );
    /** Keywords that may share a line with those above but don't matter there; they are left out. */
    private static final Set<String> OTHER_KEYWORDS = Set.of(
        "haste", "flash", "prowess", "changeling", "devoid", "undying", "persist", "exalted", "cascade",
        "convoke", "delve", "storm", "partner"
    );
    private static final Pattern WARD = Pattern.compile("ward(?:\\s|—|-|$).*");
    private static final Pattern REMINDER_TEXT = Pattern.compile("\\s*\\([^)]*\\)\\s*$");
    private static final Pattern LANDWALK = Pattern.compile("(?:[a-z]+ )?[a-z]+walk");
    /** Keywords that stop some creatures from blocking; flying is weighed on its own, against reach. */
    private static final Set<String> BLOCK_EVASION = Set.of("shadow", "horsemanship", "fear", "intimidate", "skulk");

    private final BridgeViewLocator viewLocator;

    public BridgeCardFormatter(BridgeViewLocator viewLocator) {
        this.viewLocator = viewLocator;
    }

    public String safeDisplayName(CardView cv) {
        // An ability on the stack, or one offered as a choice (the order of triggers that happen together), is
        // named "Ability" by the server; its source card's name says which one it is.
        CardView sourceCard = cv instanceof StackAbilityView sav ? sav.getSourceCard()
            : cv instanceof AbilityView av ? av.getSourceCard() : null;
        if (sourceCard != null) {
            String sourceName = sourceCard.getDisplayName();
            if (sourceName == null || sourceName.isEmpty()) {
                sourceName = sourceCard.getName();
            }
            if (sourceName != null && !sourceName.isEmpty()) {
                return sourceName;
            }
        }
        String name = cv.getDisplayName();
        if (name == null || name.isEmpty()) {
            name = cv.getName() != null ? cv.getName() : "Unknown";
        }
        return name;
    }

    public Map<String, Object> buildCardInfoMap(CardView cv) {
        var info = new HashMap<String, Object>();
        info.put("name", safeDisplayName(cv));
        String manaCost = cv.getManaCostStr();
        if (manaCost != null && !manaCost.isEmpty()) {
            info.put("mana_cost", manaCost);
        }
        if (cv.isLand()) {
            info.put("is_land", true);
        }
        if (cv.isCreature() && cv.getPower() != null) {
            info.put("power", cv.getPower());
            info.put("toughness", cv.getToughness());
        }
        List<String> rules = BridgePromptFormatting.stripHtmlList(cv.getRules());
        if (rules != null && !rules.isEmpty()) {
            info.put("rules", rules);
        }
        return info;
    }

    /**
     * The keywords a permanent has now, from its rules text, which includes abilities other cards give it
     * (a Servo Token with Krang's flying). Only lines made of keywords alone count: "Other artifact creatures
     * you control have flying" is not the card's own flying. Also its own "can't block" / "can't be blocked".
     */
    public static List<String> keywords(CardView cv) {
        var found = new ArrayList<String>();
        if (cv == null) {
            return found;
        }
        List<String> rules = BridgePromptFormatting.stripHtmlList(cv.getRules());
        if (rules == null) {
            return found;
        }
        String name = cv.getName() == null ? "" : cv.getName().toLowerCase(Locale.ROOT);
        for (String rule : rules) {
            if (rule == null) {
                continue;
            }
            String line = REMINDER_TEXT.matcher(rule.replace("&mdash;", "—").trim()).replaceAll("")
                .toLowerCase(Locale.ROOT);
            line = line.endsWith(".") ? line.substring(0, line.length() - 1).trim() : line;
            if (line.isEmpty()) {
                continue;
            }
            if (WARD.matcher(line).matches()) {
                addOnce(found, line.replaceFirst("^ward\\s*[—-]\\s*", "ward: "));
                continue;
            }
            String subject = line.startsWith("{this} ") ? "{this} "
                : !name.isEmpty() && line.startsWith(name + " ") ? name + " " : null;
            if (subject != null) {
                String rest = line.substring(subject.length());
                if (rest.startsWith("can't block") || rest.startsWith("can block only")
                        || rest.startsWith("can't be blocked")) {
                    addOnce(found, rest);
                }
                continue;
            }
            var parts = new ArrayList<String>();
            for (String part : line.split(",\\s*|;\\s*")) {
                String keyword = part.trim().replaceFirst("^and ", "");
                if (OTHER_KEYWORDS.contains(keyword)) {
                    continue;
                }
                if (!isKeyword(keyword)) {
                    parts = null;
                    break;
                }
                parts.add(keyword);
            }
            if (parts != null) {
                parts.forEach(keyword -> addOnce(found, keyword));
            }
        }
        return found;
    }

    /** Adds a permanent's keywords to a choice or combat entry, when it has any. */
    public static void putKeywords(Map<String, Object> entry, CardView cv) {
        List<String> found = keywords(cv);
        if (!found.isEmpty()) {
            entry.put("keywords", found);
        }
    }

    /**
     * Why a creature can't block an attacker, from their keywords, or null when they don't say. The engine
     * only tells which attackers a blocker may block, not why.
     */
    public static String blockRefusalReason(CardView attacker, CardView blocker) {
        if (attacker == null) {
            return null;
        }
        List<String> attackerKeywords = keywords(attacker);
        List<String> blockerKeywords = keywords(blocker);
        String attackerName = attacker.getName();
        String blockerName = blocker == null ? "the blocker" : blocker.getName();
        if (blockerKeywords.contains("can't block")) {
            return blockerName + " can't block";
        }
        if (attackerKeywords.contains("flying") && !blockerKeywords.contains("flying")
                && !blockerKeywords.contains("reach")) {
            return attackerName + " has flying and " + blockerName + " has neither flying nor reach";
        }
        var evasion = new ArrayList<String>();
        for (String keyword : attackerKeywords) {
            if (BLOCK_EVASION.contains(keyword) || keyword.startsWith("protection from")
                    || keyword.startsWith("can't be blocked") || LANDWALK.matcher(keyword).matches()) {
                evasion.add(keyword);
            }
        }
        return evasion.isEmpty() ? null : attackerName + " has " + String.join(", ", evasion);
    }

    private static boolean isKeyword(String part) {
        return KEYWORDS.contains(part) || part.startsWith("protection from ") || part.startsWith("hexproof from ")
            || LANDWALK.matcher(part).matches();
    }

    private static void addOnce(List<String> found, String keyword) {
        if (!found.contains(keyword)) {
            found.add(keyword);
        }
    }

    String buildCardDescription(CardView cv) {
        String displayName = cv.getDisplayName();
        if (displayName == null) {
            displayName = cv.getName() != null ? cv.getName() : "Unknown";
        }
        var sb = new StringBuilder(displayName);
        if (cv instanceof PermanentView pv) {
            if (pv.isCreature() && cv.getPower() != null && cv.getToughness() != null) {
                sb.append(" (").append(cv.getPower()).append("/").append(cv.getToughness()).append(")");
            }
            if (pv.isTapped()) {
                sb.append(" [tapped]");
            }
        }
        return sb.toString();
    }

    String describeTarget(UUID targetId, CardsView cardsView, GameView gameView, UUID myPlayerId) {
        GameView view = gameView;
        if (cardsView != null) {
            CardView cv = cardsView.get(targetId);
            if (cv != null) {
                return buildCardDescription(cv) + controllerSuffix(targetId, view, myPlayerId);
            }
        }
        CardView cv = viewLocator.findCardViewById(targetId, view);
        if (cv != null) {
            return buildCardDescription(cv) + controllerSuffix(targetId, view, myPlayerId);
        }
        if (view != null) {
            for (PlayerView player : view.getPlayers()) {
                if (player.getPlayerId().equals(targetId)) {
                    String desc = player.getName();
                    if (player.getPlayerId().equals(myPlayerId)) {
                        desc += " (you)";
                    }
                    return desc;
                }
            }
        }
        return "Unknown (" + targetId.toString().substring(0, 8) + ")";
    }

    public CardView buildTargetInfo(
            Map<String, Object> entry,
            UUID targetId,
            CardsView cardsView,
            GameView gameView,
            UUID myPlayerId
    ) {
        CardView cv = null;
        if (cardsView != null) {
            cv = cardsView.get(targetId);
        }
        if (cv == null) {
            cv = viewLocator.findCardViewById(targetId, gameView);
        }
        if (cv != null) {
            entry.put("name", safeDisplayName(cv));
            if (cv instanceof PermanentView pv) {
                entry.put("target_type", "permanent");
                if (pv.isCreature() && cv.getPower() != null) {
                    entry.put("power", cv.getPower());
                    entry.put("toughness", cv.getToughness());
                }
                if (pv.isTapped()) {
                    entry.put("tapped", true);
                }
                putKeywords(entry, pv);
            } else if (cv instanceof AbilityView) {
                // Two abilities of one card share its name, so the rule text tells them apart.
                entry.put("target_type", "ability");
                List<String> rules = BridgePromptFormatting.stripHtmlList(cv.getRules());
                if (rules != null && !rules.isEmpty()) {
                    entry.put("rules", rules);
                }
            } else {
                entry.put("target_type", "card");
            }
            if (gameView != null) {
                for (PlayerView player : gameView.getPlayers()) {
                    PermanentView permanent = player.getBattlefield().get(targetId);
                    if (permanent != null) {
                        String controller = controllerName(permanent, player);
                        if (!controller.equals(playerName(gameView, myPlayerId))) {
                            entry.put("controller", controller);
                        }
                        break;
                    }
                }
            }
            return cv;
        }
        if (gameView != null) {
            for (PlayerView player : gameView.getPlayers()) {
                if (player.getPlayerId().equals(targetId)) {
                    entry.put("name", player.getName());
                    entry.put("target_type", "player");
                    if (player.getPlayerId().equals(myPlayerId)) {
                        entry.put("is_you", true);
                    }
                    return null;
                }
            }
        }
        entry.put("name", "Unknown (" + targetId.toString().substring(0, 8) + ")");
        entry.put("target_type", "card");
        return null;
    }

    public List<Map<String, Object>> buildStackItems(
            GameView gameView,
            UUID myPlayerId,
            boolean includeIds,
            boolean includeRules
    ) {
        var stack = new ArrayList<Map<String, Object>>();
        if (gameView == null || gameView.getStack() == null || gameView.getStack().isEmpty()) {
            return stack;
        }
        for (CardView card : gameView.getStack().values()) {
            stack.add(buildStackItem(card, gameView, myPlayerId, includeIds, includeRules));
        }
        return stack;
    }

    Map<String, Object> buildStackItem(
            CardView card,
            GameView gameView,
            UUID myPlayerId,
            boolean includeId,
            boolean includeRules
    ) {
        var item = new HashMap<String, Object>();
        if (includeId && card.getId() != null) {
            item.put("id", viewLocator.getStableShortId(card.getId(), card, gameView));
        }
        item.put("name", safeDisplayName(card));
        addStackAbilityContext(item, card);
        if (includeRules) {
            item.put("rules", BridgePromptFormatting.stripHtmlList(card.getRules()));
        }
        if (card.getControllerName() != null) {
            // Nexus's engine sends the controller's name on stack views
            item.put("owner", card.getControllerName());
        }
        if (card.getTargets() != null && !card.getTargets().isEmpty()) {
            var targets = new ArrayList<Map<String, Object>>();
            for (UUID targetId : card.getTargets()) {
                var target = new HashMap<String, Object>();
                CardView targetCardView = viewLocator.findCardViewById(targetId, gameView);
                target.put("id", viewLocator.getStableShortId(targetId, targetCardView, gameView));
                target.put("name", describeTarget(targetId, null, gameView, myPlayerId));
                targets.add(target);
            }
            item.put("targets", targets);
        }
        return item;
    }

    private void addStackAbilityContext(Map<String, Object> item, CardView card) {
        if (!(card instanceof StackAbilityView sav)) {
            return;
        }
        CardView sourceCard = sav.getSourceCard();
        if (sourceCard != null) {
            item.put("source_card", safeDisplayName(sourceCard));
        }
        List<String> rules = BridgePromptFormatting.stripHtmlList(card.getRules());
        if (rules != null && !rules.isEmpty()) {
            item.put("ability_text", rules.get(0));
        }
    }

    private String controllerSuffix(UUID objectId, GameView gameView, UUID myPlayerId) {
        if (gameView == null || myPlayerId == null) {
            return "";
        }
        for (PlayerView player : gameView.getPlayers()) {
            PermanentView permanent = player.getBattlefield().get(objectId);
            if (permanent != null) {
                String controller = controllerName(permanent, player);
                if (controller.equals(playerName(gameView, myPlayerId))) {
                    return " (yours)";
                }
                return " (" + controller + "'s)";
            }
        }
        return "";
    }

    /**
     * Who controls a permanent. The server lists an Aura or Equipment under the player whose permanent it is
     * attached to (to show it next to that permanent), so the battlefield it is listed in can be another
     * player's: an opponent's Aura on your creature is in your battlefield. The permanent's own controller
     * says; the battlefield it is listed in is the fallback for a view without it.
     */
    static String controllerName(PermanentView permanent, PlayerView listedUnder) {
        String controller = permanent.getNameController();
        return controller != null && !controller.isEmpty() ? controller : listedUnder.getName();
    }

    private static String playerName(GameView gameView, UUID playerId) {
        for (PlayerView player : gameView.getPlayers()) {
            if (player.getPlayerId().equals(playerId)) {
                return player.getName();
            }
        }
        return null;
    }
}
