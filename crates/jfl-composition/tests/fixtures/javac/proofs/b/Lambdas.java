package b;

import a.Metal;
import java.util.function.Function;
import java.util.function.IntSupplier;
import java.util.function.IntUnaryOperator;

/** Names in a lambda, which mean what they mean around it (JLS 15.27.2). */
class Lambdas extends Places {
    IntSupplier expression() {
        return () -> LIMIT; // proves: LIMIT
    }

    IntSupplier inBlock() {
        return () -> {
            int twice = spend(1) * 2; // proves: spend
            return twice + LIMIT + 1; // proves: LIMIT
        };
    }

    IntSupplier inLambda() {
        IntUnaryOperator outer = given -> {
            IntSupplier inner = () -> saved() + given; // proves: saved
            return inner.getAsInt();
        };
        return () -> outer.applyAsInt(1);
    }

    IntSupplier typeBeforeDot() {
        return () -> Metal.cast(2); // proves: Metal
    }

    IntSupplier memberOfType() {
        return () -> Metal.cast(3); // proves: cast
    }

    Object creation() {
        Function<Object, Object> f = given -> new Purse(); // proves: Purse
        return f;
    }

    Object typedParameter() {
        Function<Purse, Object> f = (Purse given) -> given.SIDES; // proves: Purse
        return f;
    }

    IntUnaryOperator inferred() {
        return LIMIT -> LIMIT + 2; // refuses: LIMIT (the lambda's parameter)
    }

    IntUnaryOperator inferredInParentheses() {
        return (LIMIT) -> LIMIT + 3; // refuses: LIMIT (the lambda's parameter)
    }

    IntUnaryOperator typed() {
        return (int LIMIT) -> LIMIT + 4; // refuses: LIMIT (the lambda's parameter)
    }

    Function<Purse, Integer> typeName() {
        return Metal -> Metal.DENSITY + 5; // refuses: Metal (the lambda's parameter)
    }

    Function<Purse, Integer> typeNameInParentheses() {
        return (Metal) -> Metal.DENSITY + 12; // refuses: Metal (the lambda's parameter)
    }

    Function<Purse, Integer> memberOfVariable() {
        return Metal -> Metal.DENSITY + 6; // refuses: DENSITY (the lambda's parameter is before it)
    }

    IntUnaryOperator thisBesideParameter() {
        return size -> this.size + 7; // proves: size
    }

    IntUnaryOperator thisCallBesideParameter() {
        return saved -> this.saved() + 8; // proves: saved
    }

    IntSupplier localOfLambda() {
        return () -> {
            int size = 1;
            return size + 9; // refuses: size (a local variable)
        };
    }

    int afterLambda() {
        IntUnaryOperator f = size -> 1;
        return size + 10; // refuses: size (any binder of the callable counts)
    }

    Object anonymousInLambda() {
        return (IntSupplier) () -> new Purse() {
            int size = 4;

            int f() {
                return size + 11; // refuses: size (another object's)
            }
        }.f();
    }
}
