package d;

/** A class with a member type by the name of one of the package. */
class Purse {
    static class Coin {
        static int SIDES = 9;
    }

    int f() {
        return Coin.SIDES; // proves: SIDES
    }
}
