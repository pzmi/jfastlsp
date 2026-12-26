package b;

/**
 * An array for `int...` overrides (JLS 8.4.2, 8.4.8.1), but takes no arguments one by one: such a call is of the method
 * that it overrides (15.12.2.4).
 */
class Varargs {
    interface Many {
        int m(int... a);

        int two(String s, int... a);
    }

    interface Array extends Many {
        int m(int[] a);

        int two(String s, int[] a);
    }

    abstract static class ByArray implements Array {
        Object none() {
            return m(); // proves: m
        }

        Object one() {
            return m(1); // refuses: m (not the one that takes an array)
        }

        Object more() {
            return m(1, 2); // proves: m
        }

        Object array(int[] given) {
            return m(given); // refuses: m (the arguments' types tell)
        }

        Object behindThis() {
            return this.m(2); // refuses: m (not the one that takes an array)
        }

        Object afterAnother() {
            return two("", 1); // refuses: two (not the one that takes an array)
        }
    }

    interface ArrayByDefault extends Many {
        @Override
        default int m(int[] a) {
            return 1;
        }
    }

    abstract static class ByDefault implements ArrayByDefault {
        Object array(int[] given) {
            return m(given) + 1; // refuses: m (the arguments' types tell)
        }
    }

    interface Turned {
        int t(int[] a);
    }

    interface TurnedMany extends Turned {
        int t(int... a);
    }

    abstract static class ByMany implements TurnedMany {
        Object none() {
            return t(); // proves: t
        }

        Object one() {
            return t(1); // proves: t
        }

        Object more() {
            return t(1, 2); // proves: t
        }

        Object array(int[] given) {
            return t(given); // proves: t
        }
    }

    static class Up {
        static int s(int... a) {
            return 1;
        }

        int c(int... a) {
            return 1;
        }
    }

    static class Down extends Up {
        static int s(int[] a) {
            return 2;
        }

        @Override
        int c(int[] a) {
            return 2;
        }

        Object ofClass(int[] given) {
            return c(given); // refuses: c (javac takes this one, and no call of the other compiles)
        }

        Object ofStatic() {
            return s(1); // refuses: s (not the one that takes an array)
        }

        Object behindType() {
            return Down.s(3); // refuses: s (not the one that takes an array)
        }
    }

    /** The same of a value. */
    static Object behindAValue(ByArray array, Many many, TurnedMany turned, Down down) {
        array.m(); // proves: m
        array.m(4); // refuses: m (not the one that takes an array)
        array.two("", 2); // refuses: two (not the one that takes an array)
        many.m(5); // proves: m
        turned.t(6); // proves: t
        down.s(7); // refuses: s (not the one that takes an array)
        return null;
    }

    static class Again extends Down {
        @Override
        int c(int... a) {
            return 3;
        }

        Object ofClass() {
            return c(1) + ""; // proves: c
        }
    }
}
