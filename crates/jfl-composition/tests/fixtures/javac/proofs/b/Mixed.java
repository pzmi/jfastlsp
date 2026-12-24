package b;

import static a.Kinds.only;
import static a.Names.*;

/** A single static import imports what is static of its name: the field, and not the method. */
class Mixed {
    int f() {
        return only(1); // refuses: only (the method of the other import)
    }

    int g() {
        return only; // proves: only
    }
}
