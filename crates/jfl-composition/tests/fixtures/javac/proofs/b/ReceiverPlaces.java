package b;

import java.util.function.Function;
import java.util.function.IntSupplier;
import java.util.function.ToIntFunction;

/** Members behind a variable of a lambda, a `switch` or an initializer (JLS 6.3, 8.6, 8.7, 14.11, 15.27). */
class ReceiverPlaces {
    static final int STEP = 1;

    /** A field by the variables' name, of a type with the same members. */
    static Sack bag = new Sack();

    static class Purse {
        int depth = 1;

        int count(int seed) {
            return seed;
        }
    }

    static class Sack {
        int depth = 2;

        int count(int seed) {
            return seed + 1;
        }
    }

    int lambdaParameter() {
        ToIntFunction<Purse> typed = (Purse bag) -> bag.count(1); // proves: count
        ToIntFunction<Purse> block = (final Purse bag) -> {
            return bag.depth; // proves: depth
        };
        ToIntFunction<Purse> bare = bag -> bag.count(2); // refuses: count (no type is written)
        ToIntFunction<Purse> inferred = (bag) -> bag.count(3); // refuses: count (no type is written)
        ToIntFunction<Purse> variable = (var bag) -> bag.count(4); // refuses: count (no type is written)
        ToIntFunction<Purse[]> array = (Purse[] bag) -> bag.length; // refuses: length (an array's)
        return bag.count(5); // refuses: count (the field, no lambda's parameter is in scope)
    }

    int lambdaInALambda(Purse outer) {
        Function<Purse, IntSupplier> made = (Purse bag) -> () -> bag.count(6) + outer.count(7); // proves: count
        IntSupplier local = () -> {
            Purse bag = new Purse();
            return bag.count(8); // proves: count
        };
        return bag.depth + 1; // refuses: depth (the field)
    }

    int lambdaWithAClass() {
        ToIntFunction<Purse> typed = (Purse bag) -> {
            class Purse {}
            return bag.count(9); // refuses: count (a class of the callable has the type's name)
        };
        return 0;
    }

    int groups(int given) {
        switch (bag.count(10)) { // refuses: count (the field)
            case 1:
                Purse bag = new Purse();
                given = bag.count(11); // proves: count
            case 2:
                bag = new Purse();
                {
                    return bag.count(12); // proves: count
                }
            default:
                bag = new Purse();
                return bag.depth + 2; // proves: depth
        }
    }

    int groupBefore(int given) {
        switch (given) {
            case 1:
                return bag.count(13); // refuses: count (the field, the variable is of a later group)
            default:
                Purse bag = new Purse();
                return bag.count(14); // proves: count
        }
    }

    int blockOfAGroup(int given) {
        switch (given) {
            case 1: {
                Purse bag = new Purse();
                given = bag.count(15); // proves: count
            }
            default:
                return bag.count(16); // refuses: count (the field, the variable's block is over)
        }
    }

    int rules(int given) {
        return switch (given) {
            case 1 -> {
                Purse bag = new Purse();
                yield bag.count(17); // proves: count
            }
            case 2 -> bag.count(18); // refuses: count (the field, the variable is of another rule)
            default -> {
                Sack bag = new Sack();
                yield bag.count(19); // proves: count
            }
        };
    }

    int patterns(Object given) {
        return switch (given) {
            case Purse bag -> bag.count(20); // refuses: count (a pattern's variable)
            case Sack sack when sack.depth > 3 -> 1; // refuses: depth (in the label)
            default -> bag.count(21); // refuses: count (the field)
        };
    }

    /** The labels end before the first arrow (IDX-75), and a parameter with a type is never read as a part of one. */
    ToIntFunction<Purse> pastTheArrow(int given, boolean open, Purse outer) {
        ToIntFunction<Purse> made =
                switch (given) {
                    case 10 + STEP -> bag -> bag.count(22); // refuses: count (the lambda's parameter)
                    case 20 + STEP -> (Purse bag) -> bag.count(23); // proves: count
                    case 30 + STEP -> bag -> outer.count(24); // refuses: count (read past the arrow)
                    default -> (Purse bag) -> bag.count(25); // proves: count
                };
        return switch ((Object) given) {
            case Integer n when !open -> bag -> bag.count(26); // refuses: count (the lambda's parameter)
            default -> made;
        };
    }

    {
        Purse bag = new Purse();
        int held = bag.count(27); // proves: count
    }

    {
        int held = bag.count(28); // refuses: count (the field, the variable is another initializer's)
        Purse bag = new Purse();
    }

    static {
        for (Purse bag = new Purse(); ; ) {
            int held = bag.count(29); // proves: count
            break;
        }
        IntSupplier after = () -> bag.count(30); // refuses: count (the field)
    }

    /** A type of the initializer has the name of the variable's. */
    static {
        class Purse {
            int count(int seed) {
                return seed + 2;
            }
        }
        Purse bag = new Purse();
        int held = bag.count(31); // refuses: count (a local class's)
    }

    ToIntFunction<Purse> field = (Purse bag) -> bag.count(32); // proves: count
    ToIntFunction<Purse> local = given -> {
        Purse bag = new Purse();
        return bag.count(33); // proves: count
    };
    ToIntFunction<Purse> classes = (Purse bag) -> {
        interface Purse {}
        return bag.count(34); // refuses: count (a type of the initializer has the name)
    };
    int beside = bag.count(35); // refuses: count (the field)
}
