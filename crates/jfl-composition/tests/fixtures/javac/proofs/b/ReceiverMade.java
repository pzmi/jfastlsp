package b;

import java.util.Iterator;
import java.util.List;

/** Members behind `new`, a cast, and a `var` that `new` begins (JLS 14.4.1, 15.9, 15.16). */
class ReceiverMade {
    static class Purse {
        int depth = 1;
        Purse next;

        int count(int seed) {
            return seed;
        }
    }

    static class Box<E> {
        int count(int seed) {
            return 2;
        }

        static class Lid {
            int count(int seed) {
                return 3;
            }
        }

        class Inner {
            int count(int seed) {
                return 4;
            }
        }
    }

    /** `Box` has one too. */
    class Inner {
        int count(int seed) {
            return 5;
        }
    }

    static class Till implements AutoCloseable {
        int depth = 6;

        @Override
        public void close() {}
    }

    /** Its own `depth` is not that of what it goes through. */
    static class Purses implements Iterable<Purse> {
        int depth = 7;

        @Override
        public Iterator<Purse> iterator() {
            return List.<Purse>of().iterator();
        }
    }

    interface Wide {
        int take(Object given);
    }

    interface Narrow {
        int take(String given);
    }

    int made() {
        return new Purse().count(1); // refuses: count (a type written here, later)
    }

    int madeField() {
        return new Purse().depth + 1; // refuses: depth (a type written here, later)
    }

    int madeOfArguments() {
        return new Box<String>().count(2); // refuses: count (a type written here, later)
    }

    int madeByADiamond() {
        return new Box<>().count(3); // refuses: count (a type written here, later)
    }

    int madeOfANestedType() {
        return new Box.Lid().count(4); // refuses: count (a type written here, later)
    }

    int madeWithABody() {
        return new Purse() {
            int count(int seed) {
                return 8;
            }
        }.count(5); // refuses: count (the class with the body has its own)
    }

    int madeWithABodyInParentheses() {
        return ((Purse) new Purse() {
            int count(int seed) {
                return 9;
            }
        }).count(6); // refuses: count (a type written here, later)
    }

    int madeInAnother(Box<String> box) {
        return box.new Inner().count(7); // refuses: count (a type of what is before `new`)
    }

    int madeArray() {
        return new Purse[1].length; // refuses: length (an array's)
    }

    int cast(Object o) {
        return ((Purse) o).count(8); // refuses: count (a type written here, later)
    }

    int castOfArguments(Object o) {
        return ((Box<?>) o).count(9); // refuses: count (a type written here, later)
    }

    int castToTwo(Object o) {
        return ((Wide & Narrow) o).take("s"); // refuses: take (of two types)
    }

    int castToTwoTheOtherWay(Object o) {
        return ((Narrow & Wide) o).take(o); // refuses: take (of two types)
    }

    int castToAnArray(Object o) {
        return ((Purse[]) o).length + 1; // refuses: length (an array's)
    }

    @SuppressWarnings("unchecked")
    <Box extends Purse> int castToATypeVariable(Object o) {
        return ((Box) o).count(10); // refuses: count (a type variable)
    }

    int castOfTheResult(Purse purse) {
        return (int) purse.count(11); // proves: count
    }

    int inferred() {
        var purse = new Purse();
        return purse.count(12); // refuses: count (a type written here, later)
    }

    int inferredInAHeader() {
        for (var purse = new Purse(); purse.depth < 3; ) { // refuses: depth (a type written here, later)
            return purse.count(13); // refuses: count (a type written here, later)
        }
        return 0;
    }

    int inferredResource() {
        try (var till = new Till()) {
            return till.depth; // refuses: depth (a type written here, later)
        }
    }

    int inferredWithABody() {
        var purse = new Purse() {
            int count(int seed) {
                return 10;
            }
        };
        return purse.count(14); // refuses: count (the class with the body has its own)
    }

    int inferredOfAMember() {
        var box = new Pair().right;
        return box.count(15); // refuses: count (the type of a member)
    }

    int inferredInAnother(Box<String> outer) {
        var inner = outer.new Inner();
        return inner.count(16); // refuses: count (a type of what is before `new`)
    }

    int inferredArray() {
        var purses = new Purse[1];
        return purses.length + 2; // refuses: length (an array's)
    }

    int inferredOfTwo(boolean first) {
        var purse = first ? new Purse() : new Purse().next;
        return purse.count(17); // refuses: count (not `new` alone)
    }

    int inferredThroughAll() {
        int sum = 0;
        for (var purse : new Purses()) {
            sum += purse.depth; // refuses: depth (of what the loop goes through)
        }
        return sum;
    }

    static class Pair {
        Box<String> right = new Box<>();

        int count(int seed) {
            return 11;
        }
    }
}
