package demo.cached;

import lib.Absent;
import lib.Kept;
import lib.Plain;

class Shelf extends Kept {
    void check(Shelf a) {}

    void use(Shelf other) {
        check(other);
    }
}

class Crate extends Plain {
    void check(Crate a) {}

    void use(Crate other) {
        check(other);
    }
}

class Bin extends Absent {
    void check(Bin a) {}

    void use(Bin other) {
        check(other);
    }
}
