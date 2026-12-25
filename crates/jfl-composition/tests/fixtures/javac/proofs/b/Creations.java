package b;

import java.util.function.IntSupplier;

/** Creations of an inner class: a member of the type of what is before `new`, not a name in scope (JLS 15.9.1). */
class Creations {
    static class Outer {
        Outer next;

        class Inner {
            Inner(int seed) {}

            <T> Inner(T seed, int times) {}
        }

        class Of<T> {}

        class Bare {}
    }

    class Inner {
        Inner(int seed) {}

        <T> Inner(T seed, int times) {}
    }

    class Of<T> {}

    class Bare {}

    Object inScope() {
        return new Inner(1); // proves: Inner
    }

    Object behindVariable(Outer outer) {
        return outer.new Inner(1); // refuses: Inner (the outer one's)
    }

    Object behindField(Outer outer) {
        return outer.next.new Inner(2); // refuses: Inner (the outer one's)
    }

    Object behindCreation() {
        return new Outer().new Inner(3); // refuses: Inner (the outer one's)
    }

    Object behindComment(Outer outer) {
        return outer. /* new */ new /* of */ Inner(4); // refuses: Inner (the outer one's)
    }

    Object withTypeArguments(Outer outer) {
        return outer.new <String>Inner("", 5); // refuses: Inner (the outer one's)
    }

    Object ofGeneric(Outer outer) {
        return outer.new Of<String>(); // refuses: Of (the outer one's)
    }

    Object withoutConstructor(Outer outer) {
        return outer.new Bare(); // refuses: Bare (the outer one's)
    }

    Object withBody(Outer outer) {
        return outer.new Inner(6) {}; // refuses: Inner (the outer one's)
    }

    Object behindThis() {
        return this.new Inner(7); // refuses: Inner (behind an expression)
    }

    /** What else stands behind an expression or a type before a keyword. */
    interface Lender {
        default int lent() {
            return 1;
        }
    }

    static class Borrower extends Outer.Inner implements Lender {
        Borrower(Outer outer) {
            outer.super(8);
        }

        @Override
        public int lent() {
            return Lender.super.lent(); // refuses: lent (the interface's)
        }

        int reference() {
            IntSupplier s = Lender.super::lent; // refuses: lent (the interface's)
            return s.getAsInt();
        }

    }

    <T> int counted() {
        return 2;
    }

    int withArgumentsBehindThis() {
        return this.<String>counted(); // refuses: counted (type arguments before the name)
    }

    /** Fields by the names of the types: a type's name before `super`, a variable's elsewhere. */
    static class Named implements Lender {
        Named Lender;

        IntSupplier inherited() {
            return Lender.super::lent; // refuses: Lender (a type, not the field)
        }

        int called() {
            return 1 + Lender.super.lent(); // refuses: Lender (a type, not the field)
        }

        IntSupplier ofField() {
            return Lender::lent; // refuses: Lender (before `::` nothing is read)
        }
    }
}
