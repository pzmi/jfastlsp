package a;

import static a.Names.*;
import static a.Safe.only;

/** A single static import of a name that is also a private method's, in its own package. */
class OneStaticPrivate {
    int f() {
        return only(1); // refuses: only (the import has the field alone, so the one imported on demand is meant)
    }

    int g() {
        return only; // proves: only
    }
}
