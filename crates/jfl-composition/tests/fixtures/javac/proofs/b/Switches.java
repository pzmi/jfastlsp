package b;

import a.Metal;
import a.Suit;

/** Names in a `switch` (JLS 6.3, 14.11.1, 14.28). */
class Switches extends Places {
    int selector() {
        switch (size) { // proves: size
            case LIMIT: // refuses: LIMIT (a label)
                return size + 20; // proves: size
            case 11:
                int local = spend(21); // proves: spend
                return local;
            default:
                local = LIMIT + 22; // proves: LIMIT
                return local;
        }
    }

    int rules(Suit suit) {
        return switch (suit) {
            case HEARTS -> LIMIT; // proves: LIMIT
            case CLUBS -> { // refuses: CLUBS (a constant of the selector's type)
                int twice = Metal.cast(23); // proves: Metal
                yield size; // proves: size
            }
            default -> throw new IllegalStateException("" + saved()); // proves: saved
        };
    }

    int localOfAnotherGroup(int given) {
        switch (given) {
            case 1:
                int size = 2;
                return size;
            default:
                size = 3;
                return size + 24; // refuses: size (the other group's variable)
        }
    }

    int pattern(Object given) {
        return switch (given) {
            case Purse size -> size.SIDES + 25; // refuses: size (a pattern's variable)
            case Integer n when n > LIMIT -> 26; // refuses: LIMIT (in the label)
            default -> this.size + 27; // proves: size
        };
    }

    int patternElsewhere(Object given) {
        return switch (given) {
            case Purse size -> 1;
            default -> size + 28; // refuses: size (any binder of the callable counts)
        };
    }

    int recordPattern(Object given) {
        return switch (given) {
            case Pair(int size, var other) -> size + 29; // refuses: size (a pattern's variable)
            default -> LIMIT + 30; // proves: LIMIT
        };
    }

    record Pair(int left, int right) {}

    /** A constant's name in a label is the selector's, whatever is in scope. */
    enum Side {
        HEADS,
        TAILS;

        static final Suit HEARTS = null;

        static int label(Suit suit) {
            return switch (suit) {
                case HEARTS -> 31; // refuses: HEARTS (a constant of the selector's type)
                default -> HEARTS.ordinal(); // proves: HEARTS
            };
        }
    }
}
