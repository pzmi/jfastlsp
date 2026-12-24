package b;

import static a.Names.Coin;

import a.Coin;

/** A static import of a field by the name of a type. */
class OneStatic {
    int f() {
        return a.Coin.flip(1) + Coin; // proves: Coin
    }
}
