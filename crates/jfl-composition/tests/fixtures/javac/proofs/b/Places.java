package b;

/** What the names of `Lambdas`, `Switches` and `Initializers` mean. */
class Places {
    static class Purse {
        int SIDES = 5;
        int DENSITY = 6;
    }

    static final int LIMIT = 10;
    int size = 3;

    static int spend(int coins) {
        return coins;
    }

    int saved() {
        return size + 100; // proves: size
    }
}
