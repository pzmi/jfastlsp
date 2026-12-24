package d;

import java.util.*;

/** Types of the package, each in a file of the same directory. */
@Process // proves: Process
class Beside extends Mint { // proves: Mint
    List list; // proves: List

    int f(Coin coin) { // proves: Coin
        Side side = null; // proves: Side
        return Side.depth; // proves: depth
    }

    Coin g() {
        return strike(); // proves: strike
    }

    Object h() {
        return new Coin(); // proves: Coin
    }

    <Coin> Object i(Coin given) { // refuses: Coin (a type parameter)
        return Mint.strike(); // proves: strike
    }

    Object j() {
        class Coin {}
        Coin own = new Coin(); // refuses: Coin (a local class)
        return own;
    }

    int k(Coin Side) {
        return Side.worth; // refuses: worth (a variable)
    }
}

/** A member type that a class of the package hands down comes before the package's own. */
class Heir extends Purse { // proves: Purse
    Coin coin; // proves: Coin

    int f() {
        return Coin.SIDES; // proves: SIDES
    }
}

/** A class above that the view lacks may have a member type of any name. */
class Shelf extends ArrayList<Coin> { // proves: Coin
    Side side; // refuses: Side (the class above may have one)

    int f() {
        return Coin.SIDES + 1; // refuses: SIDES (the same)
    }
}

/** The same, one class further up. */
class Rack extends Shelf { // proves: Shelf
    Side other; // refuses: Side (the class above Shelf may have one)
}

/** A type parameter of the class comes before the package's type. */
class Chest<Coin> {
    Coin kept; // refuses: Coin (the class's type parameter)

    Object f(Coin given) { // refuses: Coin (the same)
        return Side.depth + 1; // proves: depth
    }
}
