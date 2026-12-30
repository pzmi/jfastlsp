package b;

import static a.Shelf.SPARE;

import a.Coin;
import a.Shelf;
import java.lang.annotation.ElementType;
import java.lang.annotation.Target;
import java.util.ArrayList;
import java.util.function.IntSupplier;

/** Members behind a field, whose type is what its name means where the field is declared (JLS 6.4.1, 8.3). */
class ReceiverFields {
    static class Purse {
        int depth = 1;
        Purse next;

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

    static class Box<E> {
        int count(int seed) {
            return 3;
        }

        class Lid {
            int count(int seed) {
                return 4;
            }
        }

        static class Base {
            int count(int seed) {
                return 5;
            }
        }
    }

    /** `Box` and the name of a field of it. */
    static class Boxes {
        int count(int seed) {
            return 6;
        }
    }

    @Target({ElementType.FIELD, ElementType.TYPE_PARAMETER, ElementType.TYPE_USE})
    @interface Note {
        String value() default "";
    }

    Purse purse = new Purse();
    Purse first, second = new Purse();

    int own() {
        return purse.count(1); // proves: count
    }

    int ownField() {
        return purse.depth + 1; // proves: depth
    }

    int behindThis() {
        return this.purse.count(2); // proves: count
    }

    int firstOfTwo() {
        return first.count(3); // proves: count
    }

    int secondOfTwo() {
        return this.second.count(4); // proves: count
    }

    int besideAParameter(Sack purse) {
        return this.purse.count(5) // proves: count
                + purse.count(6); // proves: count
    }

    int besideAPattern(Object o) {
        int sum = o instanceof Sack purse ? purse.depth + 2 : 0; // refuses: depth (a pattern variable)
        return sum + purse.count(7); // refuses: count (a pattern variable of the name is about)
    }

    int inALambda() {
        IntSupplier inside = () -> purse.count(8); // proves: count
        return inside.getAsInt();
    }

    int behindTwo() {
        return purse.next.count(9); // refuses: count (behind a longer name)
    }

    class Inner {
        int around() {
            return purse.count(10); // proves: count
        }

        int aroundByItsType() {
            return ReceiverFields.this.purse.count(11); // refuses: count (behind a longer name)
        }
    }

    class InnerWithItsOwn {
        Sack purse = new Sack();

        int nearest() {
            return purse.count(12); // proves: count
        }
    }

    class InnerBelowTheLibrary extends ArrayList<String> {
        Sack sack = new Sack();

        int around() {
            return purse.count(13); // refuses: count (the class above may have a field of the name)
        }

        int own() {
            return sack.count(14); // refuses: count (the class above may have a type of the name)
        }
    }

    /** How a field's type may be written, and what comes before it. */
    static class Written {
        Box<Sack> es = new Box<>();
        Box<String>.Lid lid;
        Box.@Note(")") Base base = new Box.Base();
        @Note("a ) and a ( Sack") private final Purse noted = new Purse();
        @SuppressWarnings({"unused", ")"}) @Note Purse twice = new Purse();
        @Note("a \" and") Purse escaped = new Purse();
        Purse @Note [] before = {};
        Purse one = new Purse(), many[] = {one};
        Coin[] coins = {};

        int arguments() {
            return es.count(1); // proves: count
        }

        int argumentsBeforeADot() {
            return lid.count(2); // proves: count
        }

        int annotationInTheName() {
            return base.count(3); // proves: count
        }

        int annotationBefore() {
            return noted.count(4); // proves: count
        }

        int annotationsBefore() {
            return twice.count(5); // proves: count
        }

        int annotationWithAnEscape() {
            return escaped.count(7); // refuses: count (what is escaped may say Lombok's `lazy`, which changes the type)
        }

        Object annotatedArray() {
            return before.clone(); // refuses: clone (an array's)
        }

        int besideAnArray() {
            return one.count(6); // proves: count
        }

        Object arrayAfterTheName() {
            return many.clone(); // refuses: clone (an array's)
        }

        int array() {
            return coins.length; // refuses: length (an array's)
        }
    }

    /** Fields of a file of another package. */
    static class Below extends Shelf<Purse> {
        static class Slot {
            int room(int seed) {
                return 7;
            }
        }

        Crate mine = new Crate();

        int ofItsPackage() {
            return crate.room(1); // proves: room
        }

        int ofThisPackage() {
            return mine.room(2); // proves: room
        }

        int ofItsClass() {
            return this.slot.room(3); // proves: room
        }

        int typeVariable() {
            return held.count(4); // refuses: count (a type variable where the field is declared)
        }

        class Deeper extends Inside {
            int typeVariable() {
                return given.count(5); // refuses: count (a type variable around the field)
            }
        }
    }

    /** `Coin` is a type variable where the field is declared and a class here. */
    static class BelowOfCoins extends Shelf<Coin> {
        int typeVariable() {
            return held.weight; // refuses: weight (a type variable where the field is declared)
        }
    }

    int imported() {
        return SPARE.room(6); // proves: room
    }

    static class PrivateAbove {
        Purse hidden = new Purse();

        class Under extends Shelf<Purse> {
            int around() {
                return hidden.count(7); // proves: count
            }
        }
    }

    static class Variable<Sack extends Purse> {
        Sack sack;

        int own() {
            return sack.count(8); // refuses: count (a type variable)
        }
    }

    static class AnnotatedVariable<@Note Sack extends Purse> {
        Sack sack;

        int own() {
            return sack.count(10); // refuses: count (a type variable)
        }

        int behindThis() {
            return this.sack.count(11); // refuses: count (a type variable)
        }
    }

    static class VariableAfterAnnotations<@Note(">") E extends @Note("<") Purse, @b.ReceiverFields.Note("a") Sack extends E> {
        Sack sack;
        E first;
        Box<String> box;

        int own() {
            return sack.count(12) // refuses: count (a type variable)
                    + first.count(13) // refuses: count (a type variable)
                    + box.count(14); // proves: count
        }
    }

    interface Constants {
        Sack EACH = new Sack();
    }

    static class Constant implements Constants {
        int inherited() {
            return EACH.count(9); // proves: count
        }
    }

    /** A class by the name of a constant. */
    static class RED {
        static int tint(int seed) {
            return 8;
        }
    }

    enum Kind {
        RED {
            @Override
            int tint(int seed) {
                return 9;
            }
        },
        BLUE;

        static final Kind LAST = BLUE;

        int tint(int seed) {
            return 10;
        }

        int constant() {
            return RED.tint(1); // refuses: tint (a constant, no type is written)
        }

        int field() {
            return LAST.tint(2); // refuses: tint (a later `Enum` may have one)
        }
    }

    record Pack(Crate crate, Purse purse) {
        static class Crate {
            int room(int seed) {
                return 11;
            }
        }

        int nestedType() {
            return crate.room(3); // proves: room
        }

        int behindThis() {
            return this.purse.count(4); // refuses: count (a later `Record` may have one)
        }
    }

    record Loose(Purse... purses) {
        Object all() {
            return purses.clone(); // refuses: clone (an array's)
        }
    }
}
