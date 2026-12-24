package b;

import static a.Vault.*;

import a.Metal;

class OnDemandHeir {
    int f() {
        return Metal.DENSITY; // refuses: DENSITY (the class above the imported one may have a field of the name)
    }
}
