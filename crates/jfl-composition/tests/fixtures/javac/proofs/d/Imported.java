package d;

import static a.Coin.Side;

import a.Coin;
import java.util.List;

/** A single import of the name comes before the package's type. */
class Imported {
    Coin coin; // proves: Coin
    List<Object> list; // refuses: List (outside the view)
    Side side; // refuses: Side (a static import has it)

    int f() {
        return Coin.SIDES; // proves: SIDES
    }
}
