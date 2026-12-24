package d;

class Coin {
    static int SIDES = 4;

    int worth = 1;
}

/** A type that another file of the directory declares. */
class Mint {
    static Coin strike() { // proves: Coin
        return new Coin(); // proves: Coin
    }
}
