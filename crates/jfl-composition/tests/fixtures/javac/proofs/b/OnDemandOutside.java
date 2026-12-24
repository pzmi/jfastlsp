package b;

import static java.util.Map.*;

import a.Metal;

class OnDemandOutside {
    int f() {
        return Metal.DENSITY; // refuses: DENSITY (a class outside the view may have a field of the name)
    }
}
