package a;

import static a.Names.kin;
import static a.Names.near;

class Kin {
    int f() {
        return kin(1); // proves: kin
    }

    int g() {
        return near(1); // proves: near
    }
}
