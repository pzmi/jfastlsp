package b;

import static a.Stand.*;

import a.Coin;
import a.Metal;
import java.util.function.IntSupplier;

/** The name before a dot: a variable's, else a type's, else a package's (JLS 6.4.2, 6.5.2). */
class BeforeDot {
    static class Purse {
        int SIDES = 5;
        int DENSITY = 6;
    }

    /** By the name of the package that it is used beside. */
    static class a {
        static int depth = 1;
    }

    int type() {
        return Metal.DENSITY; // proves: Metal
    }

    int call() {
        return Metal.cast(1); // proves: Metal
    }

    Object longer() {
        return Metal.class.getName() + BeforeDot.Purse.class; // refuses: BeforeDot (a type is meant)
    }

    int insteadOfPackage() {
        return a.depth; // proves: a
    }

    int packageName() {
        return java.lang.Math.abs(1); // refuses: java (a package)
    }

    int local() {
        Purse Metal = new Purse();
        return Metal.DENSITY + 1; // refuses: Metal (a local variable)
    }

    int parameter(Purse Metal) {
        return Metal.DENSITY + 2; // refuses: Metal (a parameter)
    }

    int patternOutOfScope(Object o) {
        if (!(o instanceof Purse Metal)) {
            return a.depth + Metal.DENSITY + 3; // refuses: Metal (any binder of the callable counts)
        }
        return 1;
    }

    int localType() {
        class Metal {
            static int DENSITY = 7;
        }
        return Metal.DENSITY + 4; // refuses: Metal (a local class)
    }

    int lambda() {
        IntSupplier s = () -> Metal.DENSITY + 5; // refuses: Metal (in a lambda)
        return s.getAsInt();
    }

    static class Declared {
        Purse Metal = new Purse();

        int f() {
            return Metal.DENSITY + 6; // proves: Metal
        }

        class Within {
            int g() {
                return Metal.DENSITY + 7; // proves: Metal
            }
        }
    }

    static class Heir extends Declared {
        int h() {
            return Metal.DENSITY + 8; // proves: Metal
        }
    }

    static class Library extends java.util.ArrayList<String> {
        int i() {
            return Metal.DENSITY + 9; // refuses: Metal (the class above may have a field, or a type)
        }
    }

    static class Hiding {
        private Purse Metal = new Purse();
    }

    static class NoHeir extends Hiding {
        int j() {
            return Metal.DENSITY + 10; // proves: Metal
        }
    }

    enum Kind {
        Metal;

        int k() {
            return Metal.ordinal(); // proves: Metal
        }
    }

    /** `a.Stand` has a field of the name, and is imported on demand. */
    int onDemand() {
        return Coin.SIDES; // refuses: Coin (a static import on demand has a field of the name)
    }
}
