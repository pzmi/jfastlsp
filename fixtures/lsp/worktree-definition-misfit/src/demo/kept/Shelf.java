package demo.kept;

import lib.Kept;

class Shelf extends Kept {
    static void same(Shelf a, Shelf b) {}

    void use(Shelf other) {
        same("a", "b");
        same(this, other);
    }
}
