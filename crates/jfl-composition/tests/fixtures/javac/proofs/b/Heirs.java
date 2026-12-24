package b;

import a.Names;

/** Members that only a type of another file declares. */
class Heirs extends Names {
    int f() {
        return own; // proves: own
    }

    int g() {
        return only(1); // proves: only
    }

    int h() {
        return this.fields; // proves: fields
    }

    int i() {
        return this.instance(1); // proves: instance
    }
}
