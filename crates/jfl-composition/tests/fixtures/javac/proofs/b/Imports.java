package b;

import a.Coin; // proves: Coin
import a.Coin.*; // refuses: Coin (on demand)
import a . Coin . Side; // proves: Side
import java.util.List; // refuses: List (outside the view)
import java.util.concurrent.*; // refuses: concurrent (a package)

import static a.Coin.flip; // refuses: flip (a static import names every member of the name)

class Imports {
    Coin coin;
    Side side;
    List<Coin> coins;
    int flipped = flip(1); // refuses: flip (an initializer)
}
