package b;

import a.Shape;

/** A name behind a simple one that is a type's, and not a member that is a value. */
class Qualified implements Shape {
    static int Inner = 1;

    class Inner {
        int count = 2;

        int f() {
            return Qualified.Inner.this.count; // refuses: Inner (a type's name)
        }

        int g() {
            return Qualified.Inner + 0; // proves: Inner
        }
    }

    public int around() {
        return Shape.super.around(); // refuses: around (behind super)
    }
}
