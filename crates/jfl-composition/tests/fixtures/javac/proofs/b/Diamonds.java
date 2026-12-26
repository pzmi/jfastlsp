package b;

/** An interface reached by more than one path (JLS 8.3, 8.4.8, 8.5, 9.4.1). */
class Diamonds {
    interface Root {
        int DEPTH = 1;

        int plain(int seed);

        default int over(int seed) {
            return seed;
        }

        static int made(int seed) {
            return seed;
        }

        class Leaf {
            static int SIZE = 2;
        }
    }

    interface Left extends Root {
        @Override
        default int over(int seed) {
            return seed + 1;
        }
    }

    interface Right extends Root {}

    interface Top extends Left, Right {}

    abstract static class LeftFirst implements Left, Right {
        int field() {
            return DEPTH; // proves: DEPTH
        }

        int type() {
            return Leaf.SIZE; // proves: SIZE
        }

        int call() {
            return plain(1); // proves: plain
        }

        int overridden() {
            return over(2); // proves: over
        }

        int byStatic() {
            return Root.made(3); // proves: made
        }
    }

    abstract static class RightFirst implements Right, Left {
        int field() {
            return DEPTH + 1; // proves: DEPTH
        }

        int overridden() {
            return over(3); // refuses: over (the one that is overridden was met first)
        }
    }

    abstract static class Deep implements Root, Top {
        int call() {
            return this.plain(4); // proves: plain
        }
    }

    abstract static class Base implements Root {
        @Override
        public int over(int seed) {
            return seed + 2;
        }
    }

    abstract static class Heir extends Base implements Right {
        int overridden() {
            return over(5); // proves: over
        }
    }

    /** It overrides nothing of `Root` by itself. */
    static class Loose {
        public int over(int seed) {
            return seed + 3;
        }
    }

    abstract static class Both extends Loose implements Right, Root {
        int overridden() {
            return over(6); // refuses: over (a class's, and an interface's that it does not override)
        }
    }

    abstract static class Library implements Right, Root, java.util.Collection<String> {
        int field() {
            return DEPTH + 2; // refuses: DEPTH (the library's may have one)
        }
    }
}
