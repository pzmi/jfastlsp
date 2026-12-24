package d;

import a.Coin.*;

/** An on-demand import of the member types of a type whose name the package has too. */
class OnDemandInside {
    Coin coin; // refuses: Coin (the package's, not the type whose member types are imported)
    Side side;

    int f() {
        return Coin.SIDES; // refuses: SIDES (the same)
    }
}
