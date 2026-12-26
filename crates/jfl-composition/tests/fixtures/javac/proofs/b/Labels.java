package b;

import java.util.function.BooleanSupplier;
import java.util.function.IntPredicate;
import java.util.function.IntUnaryOperator;

/**
 * Rules of a `switch` that give a lambda (JLS 14.11.1, 15.27). The grammar reads the last operand of such a label and the
 * lambda's own parameter as one lambda, and the lambda's body as what the rule gives (IDX-75). So nothing in such a rule
 * is proved, and every use of a field here is one that its references must have.
 */
class Labels {
    static final int ONE = 1;
    static final int TWO = 2;
    static final int THREE = 3;
    static final boolean SURE = true;
    boolean ready = SURE;
    boolean open = SURE;
    int count = 1;

    static boolean holds(IntPredicate p) {
        return p.test(ONE);
    }

    IntUnaryOperator constants(int given) {
        return switch (given) {
            case ONE + TWO -> count -> count; // refuses: count (the lambda's parameter)
            case 10, 10 + ONE -> count -> count + 1; // refuses: count (the lambda's parameter)
            case -TWO -> (count) -> count + 2; // refuses: count (the lambda's parameter)
            case 20 + (TWO) -> count -> count + 3; // refuses: count (the lambda's parameter)
            case ONE + THREE -> count -> count > 1 ? count : 4; // refuses: count (the lambda's parameter)
            case 30 + ONE -> (int count) -> count + 5; // refuses: count (the lambda's parameter)
            case 40 + ONE -> other -> other + count; // refuses: count (a rule read past its arrow)
            case TWO -> count -> count + 6; // refuses: count (the lambda's parameter)
            default -> null;
        };
    }

    IntUnaryOperator last(int given) {
        return switch (given) {
            case SURE ? ONE : TWO -> count -> count + 7; // refuses: count (the lambda's parameter)
            case THREE + (int) TWO -> count -> count + 8; // refuses: count (the lambda's parameter)
            default -> null;
        };
    }

    IntUnaryOperator guards(Object given) {
        return switch (given) {
            case String s when !ready -> count -> count + 10; // refuses: count (the lambda's parameter)
            case String s when ready && open -> count -> count + 11; // refuses: count (the lambda's parameter)
            case Integer i when (Boolean) open -> count -> count + 12; // refuses: count (the lambda's parameter)
            case Integer i when i == count -> count -> count + 13; // refuses: count (the lambda's parameter)
            case Long l when holds(count -> count > 2) && ready -> count -> count + 14; // refuses: count (the lambda's parameter)
            case Long l when holds(count -> count > 3) -> count -> count + 15; // refuses: count (the lambda's parameter)
            default -> count -> count + 17; // refuses: count (the lambda's parameter)
        };
    }

    IntUnaryOperator bodies(Object given) {
        return switch (given) {
            case String s when !ready -> count -> holds(n -> n > count) ? 18 : 19; // refuses: count (the lambda's parameter)
            case String s when !open -> count -> switch (count) { case ONE + TWO -> count; default -> 20; }; // refuses: count (the lambda's parameter)
            case Integer i when ready & open -> count -> { return count + 21; }; // refuses: count (the lambda's parameter)
            case Integer i when !ready -> (IntUnaryOperator) count -> count + 22; // refuses: count (the lambda's parameter)
            case Long l when !ready -> open ? count -> count + 23 : null; // refuses: count (the lambda's parameter)
            default -> null;
        };
    }

    java.util.function.IntFunction<IntUnaryOperator> two(Object given) {
        return switch (given) {
            case String s when !ready -> other -> count -> count + other; // refuses: count (the lambda's parameter)
            case String s when !open -> count -> other -> count + other + 1; // refuses: count (the lambda's parameter)
            default -> null;
        };
    }

    IntUnaryOperator besideOne(Object given) {
        return switch (given) {
            case String s when !ready -> other -> other + count + 30; // refuses: count (a rule read past its arrow)
            case String s when holds(n -> n > 4) -> other -> other + count + 31; // proves: count
            case Integer i when ready -> other -> other + count + 32; // proves: count
            case Integer i when open == ready -> given == null ? null : other -> other + count + 33; // refuses: count (a rule read past its arrow)
            default -> other -> other + count + 34; // proves: count
        };
    }

    BooleanSupplier local(Object given) {
        boolean open = ready;
        return switch (given) {
            case String s when !open -> () -> ready;
            default -> () -> open;
        };
    }
}
