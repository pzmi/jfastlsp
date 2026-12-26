package b;

import static a.Stand.Coin;

import a.Coin;

/** A static import of a field by the name of a type, before a dot. */
class OneStaticQualifier {
    int f() {
        return Coin.SIDES; // proves: SIDES
    }
}
