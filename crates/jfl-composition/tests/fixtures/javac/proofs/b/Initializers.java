package b;

import static a.Coin.flip;

import a.Coin;
import a.Metal;
import java.util.function.IntSupplier;
import java.util.function.IntUnaryOperator;

/** Names in the initializers of fields and of types (JLS 8.3.3, 8.6, 8.7). */
class Initializers extends Places {
    int first = LIMIT; // proves: LIMIT
    int second = first + 40, third = second; // proves: second
    int fourth = spend(41); // proves: spend
    int fifth = Metal.cast(42); // proves: cast
    int sixth = this.size; // proves: size
    int[] many = {size, 43}; // proves: size
    Object made = new Purse(); // proves: Purse
    Object cast = (Coin) null; // proves: Coin
    IntSupplier later = () -> LIMIT + 44; // proves: LIMIT
    IntUnaryOperator hidden = size -> size + 45; // refuses: size (the lambda's parameter)
    IntUnaryOperator behindThis = size -> this.size + 46; // proves: size
    int chosen = switch (first) { case 1 -> size; default -> 47; }; // proves: size
    boolean tested = made instanceof Purse size && size.SIDES == 48; // refuses: size (a pattern's variable)
    static int imported = flip(49); // proves: flip

    static final int EARLY;
    static {
        int local = spend(50); // proves: spend
        EARLY = local; // proves: EARLY
    }

    static {
        int LIMIT = 1;
        spend(LIMIT + 51); // refuses: LIMIT (a local variable)
    }

    {
        first = size + 52; // proves: size
        this.third = 53; // proves: third
    }

    {
        int size = 2;
        this.size = size; // refuses: size (a local variable)
    }

    {
        Runnable r = () -> spend(size + 54); // proves: size
    }

    Object doubleBrace = new Purse() {
        int size = 5;

        {
            SIDES = size + 55; // refuses: size (another object's)
        }

        int inField = size + 56; // refuses: size (another object's)
    };

    interface Constants {
        int FIRST = 1;
        int SECOND = FIRST + 60; // proves: FIRST
        IntSupplier THIRD = () -> Metal.DENSITY; // proves: DENSITY
    }

    enum Money {
        PENNY(Metal.DENSITY); // refuses: DENSITY (the arguments of an enum's constant)

        static final int COUNT = LIMIT + 61; // refuses: LIMIT (a later `Enum` may have one)
        final int weight;

        static {
            spend(COUNT); // proves: COUNT
        }

        Money(int weight) {
            this.weight = weight + 0; // refuses: weight (the last is the parameter)
        }
    }

    static class Library extends java.util.ArrayList<String> {
        int above = LIMIT + 70; // refuses: LIMIT (the class above may have one)
        IntSupplier inLambda = () -> Metal.DENSITY + 71; // refuses: Metal (the class above may have a field, or a type)

        {
            spend(72); // refuses: spend (the class above may have one)
        }
    }
}
