package b;

import a.Level;
import a.Vault;

/** Which member a value's written type has (JLS 8.2, 8.3, 8.4.8, 15.12.2, 15.12.3). */
public class ReceiverMembers {
    /** Below a class of another package, whose `lift` and `haul` it does not inherit. */
    public static class Step extends Level {}

    int pastThePackages(Step step) {
        return step.lift(1); // proves: lift
    }

    int pastThePrivate(Step step) {
        return step.haul(1); // proves: haul
    }

    int farAbove(Step step) {
        return step.deep; // proves: deep
    }

    static class Up {
        int kept(int seed) {
            return seed;
        }

        int over(int seed) {
            return seed;
        }

        private int hidden(int seed) {
            return seed;
        }

        static int made(int seed) {
            return seed;
        }

        int size = 1;
        private int mine = 2;
    }

    static class Middle extends Up {
        private int kept(String seed) {
            return 3;
        }
    }

    static class Down extends Middle {
        @Override
        int over(int seed) {
            return seed + 1;
        }

        int size = 4;
    }

    int inherited(Down down) {
        return down.kept(1); // proves: kept
    }

    int privateWhereItIs(Middle middle) {
        return middle.kept(""); // refuses: kept (its own, and the one above takes one argument too)
    }

    int overridden(Down down) {
        return down.over(1); // proves: over
    }

    int notTheOneThatMayRun() {
        Up up = new Down();
        return up.over(2); // proves: over
    }

    int ownPrivate(Up up) {
        return up.hidden(1) + up.mine; // proves: mine
    }

    int staticMethod(Down down) {
        return down.made(1); // proves: made
    }

    int hiding(Down down) {
        return down.size; // proves: size
    }

    int hiddenOne(Middle middle) {
        return middle.size + 1; // proves: size
    }

    static class Many {
        int none() {
            return 0;
        }

        int same(int seed) {
            return 1;
        }

        int same(String seed) {
            return 2;
        }

        int same(int seed, int times) {
            return 3;
        }

        int rest(String first, Object... rest) {
            return 4;
        }

        int rest() {
            return 5;
        }
    }

    int byCount(Many many) {
        return many.same(1, 2); // proves: same
    }

    int ofOneCount(Many many) {
        return many.same("two"); // refuses: same (two take one argument)
    }

    int variable(Many many) {
        return many.rest("a", 1, 2); // proves: rest
    }

    int notVariable(Many many) {
        return many.rest(); // proves: rest
    }

    interface Root<T> {
        int take(T given);

        default int plain(int seed) {
            return seed;
        }

        @Override
        boolean equals(Object other);

        int EDGES = 6;
    }

    interface Leaf extends Root<String> {}

    static class Taker implements Root<String> {
        @Override
        public int take(String given) {
            return 7;
        }
    }

    int throughAnInterface(Leaf leaf) {
        return leaf.plain(1); // proves: plain
    }

    int constantOfAnInterface(Leaf leaf) {
        return leaf.EDGES; // proves: EDGES
    }

    int ofAParameterizedInterface(Leaf leaf) {
        return leaf.take("a"); // proves: take
    }

    int overridingAParameterizedOne(Taker taker) {
        return taker.take("b"); // refuses: take (not proved to override the interface's)
    }

    int ofObject(Leaf leaf) {
        return leaf.hashCode(); // refuses: hashCode (outside the view)
    }

    record Pair(int left, Up right) {
        int right(int seed) {
            return seed;
        }
    }

    int component(Pair pair) {
        return pair.left(); // refuses: left (a later `Record` may have one)
    }

    int componentsField(Pair pair) {
        return pair.left + 1; // proves: left
    }

    int besideAComponent(Pair pair) {
        return pair.right(1); // refuses: right (a later `Record` may have one)
    }

    enum Suit {
        CLUBS {
            @Override
            int worth(int seed) {
                return 8;
            }
        };

        int worth(int seed) {
            return 9;
        }
    }

    int ofAnEnum(Suit suit) {
        return suit.worth(1); // refuses: worth (a later `Enum` may have one)
    }

    int ofEveryEnum(Suit suit) {
        return suit.ordinal(); // refuses: ordinal (outside the view)
    }

    int belowTheLibrary(Vault vault) {
        return vault.size(); // refuses: size (outside the view)
    }
}
