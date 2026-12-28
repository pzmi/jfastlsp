package b;

import java.util.List;

/**
 * A method whose parameters are the erasure of another's overrides it (JLS 8.4.2). Javac still takes the one above
 * where the type arguments of the receiver, or a raw type on the way, make the two differ there (15.12.2.5). Only plain
 * types are the same on every receiver, so where either writes another, neither is proved, whichever javac takes.
 */
@SuppressWarnings({"rawtypes", "unchecked"})
class Erased {
    static class Up<T> {
        public int one(T a) {
            return 1;
        }

        public int array(T[] a) {
            return 1;
        }

        public int second(int a, T b) {
            return 1;
        }

        public int list(List<T> a) {
            return 1;
        }

        public <U> int own(U a) {
            return 1;
        }

        public int same(T a) {
            return 1;
        }
    }

    static class Down<T> extends Up<T> {
        @Override
        public int one(Object a) {
            return 2;
        }

        @Override
        public int array(Object[] a) {
            return 2;
        }

        @Override
        public int second(int a, Object b) {
            return 2;
        }

        @Override
        public int list(List a) {
            return 2;
        }

        @Override
        public int own(Object a) {
            return 2;
        }

        @Override
        public int same(T a) {
            return 2;
        }
    }

    static void classes(Down<Integer> down, Down<Object> objects, Integer[] many, List<Integer> given) {
        down.one(1); // refuses: one (javac takes the one above)
        objects.one(2); // refuses: one (javac takes this one, and the receiver's arguments are not read)
        down.array(many); // refuses: array (javac takes the one above)
        down.second(1, 3); // refuses: second (javac takes the one above)
        down.list(given); // refuses: list (javac takes this one; type arguments above)
        down.own(4); // refuses: own (javac takes this one; a variable above)
        down.same(5); // refuses: same (javac takes this one; a variable in both)
    }

    static class Below extends Down<Integer> {
        Object bare() {
            return one(6); // refuses: one (javac takes the one above)
        }

        Object behindThis() {
            return this.one(7); // refuses: one (javac takes the one above)
        }

        Object behindSuper() {
            return super.one(8); // refuses: one (javac takes the one above)
        }
    }

    static class Bounded<T extends Number> {
        public int bounded(T a) {
            return 1;
        }
    }

    static class BoundedDown<T extends Number> extends Bounded<T> {
        @Override
        public int bounded(Number a) {
            return 2;
        }
    }

    static class Fixed extends Up<Object> {
        @Override
        public int one(Object a) {
            return 3;
        }
    }

    static class Around<T> {
        class Within extends Up<T> {
            @Override
            public int one(Object a) {
                return 4;
            }
        }
    }

    static void bounds(BoundedDown<Integer> bounded, Fixed fixed, Around<Integer>.Within within) {
        bounded.bounded(1); // refuses: bounded (javac takes the one above)
        fixed.one(9); // refuses: one (javac takes this one; a variable above)
        within.one(10); // refuses: one (the variable is of the class around, and javac takes the one above)
    }

    static class Hidden {
        static int strings(List<String> a) {
            return 1;
        }

        static int objects(Object a) {
            return 1;
        }

        static <U> int own(U a) {
            return 1;
        }

        static <U extends Number> int number(U a) {
            return 1;
        }

        static <U extends Comparable<U>> int compared(U a) {
            return 1;
        }

        static <U extends Number & Comparable<U>> int two(U a) {
            return 1;
        }

        static <U extends Object & Runnable> int runs(U a) {
            return 1;
        }
    }

    static class Hiding extends Hidden {
        static int strings(List a) {
            return 2;
        }

        static int objects(Object a) {
            return 2;
        }

        static int own(Object a) {
            return 2;
        }

        static int number(Number a) {
            return 2;
        }

        static int compared(Comparable a) {
            return 2;
        }

        static int two(Number a) {
            return 2;
        }

        static int runs(Object a) {
            return 2;
        }
    }

    static void statics(List<String> given, Runnable task) {
        Hiding.runs(task); // refuses: runs (a second bound makes it narrower)
        Hiding.strings(given); // refuses: strings (nothing overrides a static method, and the one above is narrower)
        Hiding.objects(12); // proves: objects
        Hiding.own(13); // refuses: own (javac takes this one; a variable above)
        Hiding.number(14); // refuses: number (javac takes this one; a variable above)
        Hiding.compared("a"); // refuses: compared (the bound has arguments)
        Hiding.two(15); // refuses: two (the bound has arguments)
    }

    static class Owner<T> {
        public <U extends T> int of(U a) {
            return 1;
        }

        public <U extends T> int again(U a) {
            return 1;
        }
    }

    static class Owned<T> extends Owner<T> {
        @Override
        public int of(Object a) {
            return 2;
        }

        @Override
        public <X extends T> int again(X a) {
            return 2;
        }
    }

    static void owners(Owned<Integer> owned) {
        owned.of(16); // refuses: of (the bound is the class's variable, and javac takes the one above)
        owned.again(17); // refuses: again (javac takes this one; a variable in both)
    }

    interface WideBound {
        <U extends Comparable<U>> int compared(U a);

        <U extends Number> int number(U a);
    }

    interface NarrowBound extends WideBound {
        @Override
        int compared(Comparable a);

        @Override
        int number(Number a);
    }

    abstract static class ByNarrowBound implements NarrowBound {
        Object ofItsBound() {
            return compared("b"); // refuses: compared (javac takes the one above)
        }

        Object ofAPlainBound() {
            return number(18); // refuses: number (javac takes this one; a variable above)
        }
    }

    interface WideOne<T> {
        int one(T a);
    }

    interface NarrowOne<T> extends WideOne<T> {
        @Override
        int one(Object a);
    }

    static void interfaces(NarrowOne<Integer> narrow) {
        narrow.one(11); // refuses: one (javac takes the one above)
    }

    interface Wide<T> {
        int list(List<T> a);

        int strings(List<String> a);

        int equal(List<String> a);

        int objects(Object a);
    }

    interface Narrow<T> extends Wide<T> {
        @Override
        int list(List a);

        @Override
        int strings(List a);

        @Override
        int equal(List<String> a);

        @Override
        int objects(Object a);
    }

    abstract static class ByNarrow implements Narrow<Integer> {
        Object list(List<Integer> given, int by) {
            return list(given); // refuses: list (javac takes the one above)
        }

        Object strings(List<String> given, int by) {
            return strings(given); // refuses: strings (javac takes the one above, and no variable is in it)
        }

        Object objects() {
            return objects(2); // proves: objects
        }

        Object equal(List<String> given, int by) {
            return equal(given); // refuses: equal (javac takes this one; type arguments in both)
        }
    }

    abstract static class Abstract<T> implements WideOne<T>, Wide<T> {
        @Override
        public abstract int one(Object a);

        @Override
        public abstract int list(List a);
    }

    static class Concrete<T> implements WideOne<T>, Wide<T> {
        @Override
        public int one(Object a) {
            return 1;
        }

        @Override
        public int list(List a) {
            return 1;
        }

        @Override
        public int strings(List a) {
            return 1;
        }

        @Override
        public int equal(List a) {
            return 1;
        }

        @Override
        public int objects(Object a) {
            return 1;
        }
    }

    static void ofAnInterface(Abstract<Integer> none, Concrete<Integer> some, List<Integer> given) {
        none.one(3); // refuses: one (javac takes the interface's, for the class's has no body)
        none.list(given); // refuses: list (javac takes this one; type arguments above)
        some.one(4); // refuses: one (javac takes this one; a variable above)
        some.list(given); // refuses: list (javac takes this one; type arguments above)
    }

    static class Shadowed<T> {
        public <T> int shadowed(T a) {
            return 1;
        }
    }

    static class ShadowedDown<T> extends Shadowed<T> {
        @Override
        public int shadowed(Object a) {
            return 2;
        }
    }

    static class Both<T> {
        class Within {
            public int within(T a) {
                return 1;
            }
        }

        class Beneath extends Within {
            @Override
            public int within(Object a) {
                return 2;
            }
        }
    }

    static void variables(ShadowedDown<Integer> shadowed, Both<Integer>.Beneath beneath) {
        shadowed.shadowed(23); // refuses: shadowed (javac takes this one; a variable above)
        beneath.within(24); // refuses: within (the variable is of the class around both)
    }

    interface Plain {
        int listed(List<String> a);

        <U extends Comparable<U>> int compared(U a);

        int objects(Object a);
    }

    interface MayBeRaw<T> extends Plain {
        @Override
        int listed(List<String> a);

        @Override
        <U extends Comparable<U>> int compared(U a);

        @Override
        int objects(Object a);
    }

    abstract static class ByRaw implements MayBeRaw {
        Object listed(List<String> given, int by) {
            return listed(given); // refuses: listed (the raw type's own is erased, the one above is not)
        }

        Object compared() {
            return compared("d"); // refuses: compared (the raw type's own is erased, the one above is not)
        }

        Object objects() {
            return objects(25); // proves: objects
        }
    }

    static class AroundBoth<Q> {
        interface PlainWithin {
            int nested(List<String> a);
        }

        interface RawWithin<T> extends PlainWithin {
            @Override
            int nested(List<String> a);
        }

        interface GenericWithin<T> {
            int again(List<String> a);
        }

        interface GenericBelow<T> extends GenericWithin<T> {
            @Override
            int again(List<String> a);
        }
    }

    abstract static class ByRawWithin implements AroundBoth.RawWithin, AroundBoth.GenericBelow {
        Object nested(List<String> given, int by) {
            return nested(given); // refuses: nested (an interface has no variable of the class around it)
        }

        Object again(List<String> given, int by) {
            return again(given); // refuses: again (javac takes this one; type arguments in both)
        }
    }

    static class Erasable<T> {
        class Inner {}

        public int strings(List<String> a) {
            return 1;
        }

        public int inner(Inner a) {
            return 1;
        }

        public int plain(String a) {
            return 1;
        }
    }

    static class NotErased extends Erasable<String> {
        @Override
        public int strings(List<String> a) {
            return 2;
        }

        @Override
        public int inner(Inner a) {
            return 2;
        }

        @Override
        public int plain(String a) {
            return 2;
        }
    }

    static class RawBelow<T> extends NotErased {}

    static void rawBelow(RawBelow below, List<Integer> given, Erasable<Integer>.Inner made) {
        below.strings(given); // refuses: strings (the one above is erased, the nearer one is not)
        below.inner(made); // refuses: inner (so is the class around the type)
        below.plain(""); // proves: plain
    }

    static class Fast {
        public int strings(List<String> a) {
            return 1;
        }

        public <T> int typed(String a, Class<T> b) {
            return 1;
        }

        public int many(Class<?>... a) {
            return 1;
        }

        public <T extends Comparable<T>> int bounded(T a) {
            return 1;
        }

        /** Its type parameter has a class's name. */
        public <Down> int named(List<Down> a) {
            return 1;
        }

        public int other(List<? extends Number> a) {
            return 1;
        }

        public <T> int renamed(List<T> a) {
            return 1;
        }

        static int hidden(List<String> a) {
            return 1;
        }

        public int full(java.util.List<String> a) {
            return 1;
        }

        public int nested(List<Down> a) {
            return 1;
        }

        public int api(List<Quick> a) {
            return 1;
        }

        public int behind(HasVariables<String>.Slow a) {
            return 1;
        }
    }

    static class Faster extends Fast {
        @Override
        public int strings(List<String> a) {
            return 2;
        }

        @Override
        public <T> int typed(String a, Class<T> b) {
            return 2;
        }

        @Override
        public int many(Class<?>... a) {
            return 2;
        }

        @Override
        public <T extends Comparable<T>> int bounded(T a) {
            return 2;
        }

        @Override
        public <Down> int named(List<Down> a) {
            return 2;
        }

        @Override
        public int other(List a) {
            return 2;
        }

        @Override
        public <U> int renamed(List<U> a) {
            return 2;
        }

        static int hidden(List<String> a) {
            return 2;
        }

        @Override
        public int full(java.util.List<String> a) {
            return 2;
        }

        @Override
        public int nested(List<Down> a) {
            return 2;
        }

        @Override
        public int api(List<Quick> a) {
            return 2;
        }

        @Override
        public int behind(HasVariables<String>.Slow a) {
            return 2;
        }
    }

    static class RawOver<T> extends Faster {}

    static void withoutVariables(Faster faster, RawOver raw, List<String> given, List<Integer> numbers) {
        faster.strings(given); // proves: strings
        raw.strings(given); // proves: strings
        raw.typed("", String.class); // proves: typed
        raw.many(String.class, List.class); // proves: many
        raw.bounded("e"); // proves: bounded
        raw.named(numbers); // proves: named
        raw.other(numbers); // refuses: other (javac takes this one; the two are written differently)
        raw.renamed(numbers); // refuses: renamed (javac takes this one; the type parameters are named differently)
        RawOver.hidden(given); // proves: hidden
        raw.hidden(given); // proves: hidden
        faster.full(null); // refuses: full (javac takes this one; a name with a dot from outside)
        faster.nested(null); // proves: nested
        faster.api(null); // proves: api
        faster.behind(null); // refuses: behind (javac takes this one; an inner class of a generic one)
    }

    static class Any<T> {
        public int any(T... a) {
            return 1;
        }
    }

    static class AnyDown<T> extends Any<T> {
        @Override
        public int any(Object... a) {
            return 2;
        }
    }

    static void variableArguments(AnyDown<Integer> down) {
        down.any(28, 29); // refuses: any (javac takes the one above)
    }

    interface Quick {
        int strings(List<String> a);

        <T extends Number & Comparable<T>> int bounded(T a);
    }

    interface Quicker extends Quick {
        @Override
        int strings(List<String> a);

        @Override
        <T extends Number & Comparable<T>> int bounded(T a);
    }

    abstract static class ByQuicker<T> implements Quicker {
        Object strings(List<String> words, int by) {
            return strings(words); // proves: strings
        }

        Object bounded() {
            return bounded(26); // proves: bounded
        }
    }

    static void withoutVariables(ByQuicker raw, List<String> words) {
        raw.strings(words); // proves: strings
        raw.bounded(27); // proves: bounded
    }

    static class HasVariables<Q> {
        class Slow {
            public int strings(List<String> a) {
                return 1;
            }
        }

        class Slower extends Slow {
            @Override
            public int strings(List<String> a) {
                return 2;
            }
        }
    }

    static void inAGenericClass(HasVariables.Slower slower, List<String> given) {
        slower.strings(given); // refuses: strings (javac takes this one; the class around has variables)
    }

    /** A local and an anonymous class see the method's variable, and no summary has them. */
    static <Q> void inAGenericMethod(List<Q> own, List<String> given) {
        class Near extends Fast {
            public int of(List<Q> a) {
                return 1;
            }

            @Override
            public int strings(List<String> a) {
                return 3;
            }
        }
        class Nearer extends Near {
            @Override
            public int of(List<Q> a) {
                return 2;
            }
        }
        new Nearer().of(own); // refuses: of (javac takes this one; a local class)
        new Near().strings(given); // refuses: strings (javac takes this one; a local class)
        new Fast() {
            @Override
            public int strings(List<String> a) {
                return 4;
            }
        }.strings(given); // refuses: strings (javac takes this one; an anonymous class)
    }

    static class EscapedDown<T> extends ErasedEscaped<T> {
        @Override
        public int escaped(Object a) {
            return 2;
        }
    }

    static void escapes(EscapedDown<Integer> down, Down<? extends Number> open, Down<?> any) {
        down.escaped(19); // refuses: escaped (javac takes the one above, and its parameters are not read)
        open.one(null); // refuses: one (javac takes the one above)
        any.one("c"); // refuses: one (javac takes this one, and the receiver's arguments are not read)
    }

    static Object inALocalClass() {
        class Local extends Down<Integer> {
            Object bare() {
                return one(20); // refuses: one (javac takes the one above)
            }
        }
        return new Local().bare();
    }

    static class Tasks<T extends Runnable> {
        public int task(T a) {
            return 1;
        }
    }

    static class RunTasks<T extends Runnable> extends Tasks<T> {
        @Override
        public int task(Runnable a) {
            return 2;
        }
    }

    static void lambdas(RunTasks<Runnable> tasks) {
        tasks.task(() -> {}); // refuses: task (javac takes this one, and the receiver's arguments are not read)
    }

    record Pair<T>(T left) implements WideOne<T> {
        @Override
        public int one(Object a) {
            return 1;
        }
    }

    enum Kind implements WideOne<Object> {
        FIRST;

        @Override
        public int one(Object a) {
            return 1;
        }
    }

    static void ofARecordAndAnEnum(Pair<Integer> pair, Kind kind) {
        pair.one(21); // refuses: one (javac takes this one; a variable above)
        kind.one(22); // refuses: one (javac takes this one; a variable above)
    }
}
