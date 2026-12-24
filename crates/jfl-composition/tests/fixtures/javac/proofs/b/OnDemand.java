package b;

import static a.Names.*;

import a.Coin;
import a.Metal;

/** A field that an on-demand static import has, by the name of a type. */
class OnDemand {
    int f() {
        return Metal.DENSITY; // proves: DENSITY
    }

    int g() {
        return Metal.cast(Coin + own); // proves: cast
    }
}
