package d;

import a.Coin.*;

/** An on-demand import of the member types of a type whose name the package has too: the package's is meant. */
class OnDemandInside {
    Coin coin; // proves: Coin
    Side side;

    int f() {
        return Coin.SIDES; // proves: SIDES
    }
}
