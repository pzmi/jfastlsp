package b;

import a.Coin;
import java.util.List;
import java.util.function.Function;
import java.util.function.IntSupplier;

/** Members behind a local variable or a parameter whose type is written (JLS 6.3, 6.4, 15.11.1, 15.12.1). */
class Receivers {
    static class Purse {
        int depth = 1;
        Purse next;

        int count(int seed) {
            return seed;
        }

        List<Purse> all() {
            return List.of();
        }

        void close() {}
    }

    /** Below a type outside the view, so only a field of its own can be proved. */
    static class Till implements AutoCloseable {
        int depth = 3;
        Till next;

        @Override
        public void close() {}
    }

    static class Sack {
        int depth = 2;

        int count(int seed) {
            return seed + 1;
        }
    }

    static class Rent extends RuntimeException {
        int width = 5;
    }

    /** Each has a `width` of its own, and what is caught as one of the two has that of the class above. */
    static class RentOnce extends Rent {
        int width = 6;
    }

    static class RentTwice extends Rent {
        int width = 7;
    }

    static class Torn extends RuntimeException {
        int depth = 4;

        int part(int seed) {
            return seed;
        }
    }

    static class Worn extends RuntimeException {
        int depth = 4;

        int part(int seed) {
            return seed;
        }
    }

    static class Box<E> {
        E held;

        int size(int seed) {
            return seed;
        }

        static class Lid {
            int turn(int seed) {
                return seed;
            }
        }
    }

    int parameter(Purse purse) {
        return purse.count(1); // proves: count
    }

    int field(Purse purse) {
        return purse.depth + 1; // proves: depth
    }

    int assigned(Purse purse) {
        purse.depth = 2; // proves: depth
        return 0;
    }

    int finalAndAnnotated(@SuppressWarnings("unused") final Purse purse) {
        return purse.count(2); // proves: count
    }

    Receivers(Purse purse) {
        purse.count(3); // proves: count
    }

    int local() {
        Purse purse = new Purse();
        return purse.count(4); // proves: count
    }

    int second() {
        Purse first = null, purse = new Purse();
        return purse.count(5); // proves: count
    }

    int later() {
        Purse purse;
        purse = new Purse();
        return purse.count(6); // proves: count
    }

    int inItsOwnInitializer() {
        Purse purse = (purse = new Purse()).count(7) > 0 ? purse.next : null; // proves: next
        return 0;
    }

    int chained(Purse purse) {
        return purse.next.count(8); // refuses: count (behind a longer name)
    }

    int siblings(boolean first) {
        if (first) {
            Purse bag = new Purse();
            return bag.count(9); // proves: count
        } else {
            Sack bag = new Sack();
            return bag.count(10); // proves: count
        }
    }

    int nested() {
        Purse purse = new Purse();
        {
            Sack sack = new Sack();
            while (sack.depth > 5) { // proves: depth
                return purse.count(11); // proves: count
            }
        }
        return 0;
    }

    int forHeader() {
        int sum = 0;
        for (Purse p = new Purse(); p.depth < 3; p = p.next) { // proves: next
            sum += p.count(12); // proves: count
        }
        for (Sack p = new Sack(); p.depth < 4; ) { // proves: depth
            sum += p.count(13); // proves: count
        }
        return sum;
    }

    int each(List<Purse> purses) {
        int sum = 0;
        for (Purse purse : purses) {
            sum += purse.count(14); // proves: count
        }
        for (final Purse purse : purses) sum += purse.count(15); // proves: count
        return sum;
    }

    int resource() {
        try (Till open = new Till(); Till other = open.next) { // proves: next
            return other.depth; // proves: depth
        }
    }

    int caught() {
        try {
            return 0;
        } catch (Torn torn) {
            return torn.depth; // proves: depth
        }
    }

    int belowTheLibrary(Torn torn) {
        return torn.part(1); // refuses: part (a type above, outside the view, may have another)
    }

    int caughtOfTwo() {
        try {
            return 0;
        } catch (Torn | Worn torn) {
            return torn.hashCode(); // refuses: hashCode (of two types)
        }
    }

    int caughtOfTwoBelowOne() {
        try {
            return 0;
        } catch (RentOnce | RentTwice rent) {
            return rent.width; // refuses: width (of two types)
        }
    }

    int caughtOfOne() {
        try {
            return 0;
        } catch (RentTwice rent) {
            return rent.width + 1; // proves: width
        }
    }

    int genericArguments(Box<Sack> box) {
        return box.size(1); // proves: size
    }

    @SuppressWarnings("rawtypes")
    int raw(Box box) {
        return box.size(2); // proves: size
    }

    int nestedType(Box.Lid lid) {
        return lid.turn(1); // proves: turn
    }

    int ofAnotherFile(Coin coin) {
        return coin.weight; // proves: weight
    }

    int qualified(a.Coin coin) {
        return coin.weight + 1; // refuses: weight (the type is behind a package's name)
    }

    int array(Purse[] purses) {
        return purses.length; // refuses: length (an array's)
    }

    Object arrayAfterTheName(Purse purses[]) {
        return purses.clone(); // refuses: clone (an array's)
    }

    int variable(Purse... purses) {
        return purses.length + 1; // refuses: length (an array's)
    }

    Object localArray() {
        Purse one = new Purse(), many[] = {one};
        one.count(17); // proves: count
        return many.clone(); // refuses: clone (an array's)
    }

    <T extends Purse> int typeVariable(T purse) {
        return purse.count(18); // refuses: count (a type variable's bound)
    }

    <Purse extends Sack> int typeVariableOfATypesName(Purse purse) {
        return purse.count(19); // refuses: count (a type variable, not the class)
    }

    int localClass() {
        class Sack {
            int count(int seed) {
                return seed + 3;
            }
        }
        Sack sack = new Sack();
        return sack.count(20); // refuses: count (a local class's)
    }

    int inferred(Purse purse) {
        var next = purse.next; // proves: next
        return next.count(21); // refuses: count (no type is written)
    }

    int inferredLoop(List<Purse> purses) {
        int sum = 0;
        for (var purse : purses) {
            sum += purse.count(22); // refuses: count (no type is written)
        }
        return sum;
    }

    int library(List<Purse> purses) {
        return purses.size(); // refuses: size (outside the view)
    }

    int pattern(Object o) {
        if (o instanceof Purse purse) {
            return purse.count(23); // refuses: count (a pattern variable)
        }
        return 0;
    }

    int patternAfterwards(Object o) {
        if (!(o instanceof Purse purse)) {
            return 0;
        }
        return purse.count(24); // refuses: count (a pattern variable)
    }

    int patternBesideALocal(Object o) {
        if (o instanceof Sack bag) {
            return bag.depth + 5; // refuses: depth (a pattern variable)
        }
        Purse bag = new Purse();
        return bag.count(25); // proves: count
    }

    int lambda(Purse purse, Function<Sack, Integer> given) {
        IntSupplier inside = () -> purse.count(26); // proves: count
        Function<Sack, Integer> own = bag -> bag.count(27); // refuses: count (a lambda's parameter)
        Function<Sack, Integer> typed = (Sack bag) -> bag.count(28); // proves: count
        Purse bag = purse;
        return bag.count(29); // proves: count
    }

    int anonymous(Purse purse) {
        return new Object() {
            int f() {
                return purse.count(30); // refuses: count (in an anonymous class)
            }
        }.f();
    }

    int anonymousBesides(Purse purse) {
        Object made = new Object() {
            Sack purse = new Sack();
        };
        return purse.count(31); // proves: count
    }

    int statement(Purse purse) {
        purse.close(); // proves: close
        synchronized (purse.next) { // proves: next
            return 1;
        }
    }

    int parenthesized(Purse purse) {
        return (purse).count(32); // refuses: count (behind parentheses)
    }

    int reference(Purse purse) {
        Function<Integer, Integer> f = purse::count; // refuses: count (a method reference)
        return f.apply(1);
    }

    /** Fields by the name of a variable whose scope does not hold the use. */
    static class Hiding {
        Hidden bag = new Hidden();

        static class Hidden {
            int depth = 7;
            Purse next;
            List<Purse> each;

            int count(long seed) {
                return 8;
            }

            void end() {}
        }

        int before() {
            int held = bag.count(33); // refuses: count (the field, a variable of the name is declared after)
            Purse bag = new Purse();
            return held + bag.count(34); // proves: count
        }

        int loopedOver() {
            int sum = 0;
            for (Purse bag : bag.each) { // refuses: each (the field, not the loop's variable)
                sum += bag.count(35); // proves: count
            }
            return sum;
        }

        int resourceIsOver() {
            try (Till bag = new Till()) {
                return bag.depth + 10; // proves: depth
            } catch (IllegalStateException e) {
                return bag.count(37); // refuses: count (the field, a resource is not in scope here)
            } finally {
                bag.end(); // refuses: end (the field, a resource is not in scope here)
            }
        }

        int blockIsOver() {
            {
                Purse bag = new Purse();
                bag.count(38); // proves: count
            }
            return bag.depth + 9; // refuses: depth (the field, after the block of a variable of the name)
        }

        int loopIsOver() {
            do {
                Purse bag = new Purse();
                bag.count(50); // proves: count
            } while (bag.depth > 8); // refuses: depth (the field, the block of a variable of the name is over)
            return 0;
        }

        int patternAfterALoop(Object o) {
            while (!(o instanceof Purse bag)) {
                o = new Purse();
            }
            return bag.count(51); // refuses: count (a pattern variable)
        }

        int declaredBesides() {
            Purse first = bag.next, bag = new Purse(); // refuses: next (the field, the variable comes after)
            return bag.count(52); // proves: count
        }

        Object arrayInALoop(List<Purse[]> many) {
            for (Purse bag[] : many) {
                return bag.clone(); // refuses: clone (an array's)
            }
            return null;
        }

        int parameter(Purse bag) {
            return bag.count(39); // proves: count
        }

        int behindThis(Purse bag) {
            return this.bag.count(40); // proves: count
        }
    }

    /** A type variable of the type around by the name of a class. */
    static class Around<Sack> {
        int f(Sack sack, Purse purse) {
            sack.hashCode(); // refuses: hashCode (a type variable)
            return purse.count(41); // proves: count
        }
    }

    enum Kind {
        ONE;

        int of(Purse purse) {
            return purse.count(42); // refuses: count (a later `Enum` may have one)
        }
    }

    record Pair(Purse left) {
        int of(Purse purse) {
            return purse.count(43); // refuses: count (a later `Record` may have one)
        }
    }

    interface Shape {
        default int of(Purse purse) {
            return purse.count(44); // proves: count
        }
    }
}
