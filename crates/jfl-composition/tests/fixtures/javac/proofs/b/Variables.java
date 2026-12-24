package b;

import a.Coin;
import a.Metal;
import a.Suit;
import java.util.List;
import java.util.function.Function;

/** Variables by the name of a type, which are meant before it (JLS 6.4.2). */
class Variables {
    static class Purse {
        int SIDES = 5;
        int DENSITY = 6;

        int flip(int seed) {
            return seed;
        }
    }

    int local() {
        Purse Coin = new Purse();
        return Coin.SIDES; // refuses: SIDES (a local variable)
    }

    int parameter(Purse Coin) {
        return Coin.flip(1); // refuses: flip (a parameter)
    }

    int pattern(Object o) {
        if (o instanceof Purse Coin) {
            return Coin.flip(2); // refuses: flip (a pattern variable)
        }
        return 0;
    }

    int patternOutOfScope(Object o) {
        if (!(o instanceof Purse Coin)) {
            return Coin.flip(3); // refuses: flip (any binder of the callable counts)
        }
        return 1;
    }

    int caught() {
        try {
            return Metal.DENSITY; // refuses: DENSITY (a catch's parameter)
        } catch (IllegalStateException Metal) {
            return 0;
        }
    }

    int loop(List<Purse> purses) {
        int sum = 0;
        for (Purse Metal : purses) {
            sum += Metal.DENSITY + 0; // refuses: DENSITY (a loop's variable)
        }
        return sum;
    }

    int lambda() {
        Function<Purse, Integer> f = Coin -> Coin.flip(4); // refuses: flip (a lambda's parameter)
        return f.apply(new Purse()) + Coin.flip(5); // refuses: flip (the lambda's binds in the callable)
    }

    int localType() {
        class Coin {
            static int flip(int seed) {
                return seed;
            }
        }
        return Coin.flip(6); // refuses: flip (a local class)
    }

    <Suit extends Purse> int typeParameter(Suit s) {
        return a.Suit.first().ordinal(); // refuses: first (behind a longer name)
    }

    /** What the scope rules offered wrongly on the corpora: a field that a variable hides. */
    static class Hidden {
        int plan = 1;

        int byPattern(Object o) {
            if (o instanceof Purse plan) {
                return plan.SIDES;
            }
            return plan; // refuses: plan (a pattern variable has the name)
        }

        int byAnonymous() {
            Purse purse =
                    new Purse() {
                        int plan = 2;

                        @Override
                        int flip(int seed) {
                            return plan + 3; // refuses: plan (a field of an anonymous class)
                        }
                    };
            return purse.flip(1);
        }

        int byLambdaInAnonymous(int seed) {
            Object made =
                    new Object() {
                        int f(int plan) {
                            return plan + 1; // refuses: plan (a parameter inside an anonymous class)
                        }
                    };
            return made.hashCode() + seed;
        }
    }
}
