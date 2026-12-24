package b;

import static a.Coin.flip;
import static a.Names.flip;

import a.Names;

class Twice {
    int f() {
        return flip(1, 2); // refuses: flip (two imports have the name)
    }

    int g() {
        return Names.flip(1); // proves: flip
    }
}
