package b;

import java.lang.annotation.ElementType;
import java.lang.annotation.Target;
import java.util.List;
import java.util.function.Function;
import java.util.function.IntSupplier;
import java.util.function.IntUnaryOperator;
import java.util.function.Supplier;

/**
 * Uses of a field where a local variable of its name is about but not in scope, or a member stands before it (JLS 6.3,
 * 6.4.1). Every use of a field here is one that its references must have (IDX-73).
 */
class OutOfScope {
    static class Bag implements AutoCloseable {
        int depth;
        List<Bag> each = List.of();
        Bag next;

        Bag get() {
            return this;
        }

        @Override
        public void close() {}
    }

    @interface Size {
        int value();
    }

    Bag bag = new Bag();
    static final int limit = 3;
    int count = 1;
    int[] counts = {1};

    int beforeItsDeclarator() {
        int first = bag.depth, other = count;
        Bag bag = this.bag, last = bag;
        int count = other + 1, more = count;
        return first + last.depth + bag.depth + more;
    }

    int inAnEarlierDeclarator() {
        Bag first = bag, bag = first;
        return bag.depth;
    }

    int afterABlock() {
        {
            Bag bag = new Bag();
            bag.close();
        }
        return bag.depth;
    }

    int eachOfItself() {
        int sum = 0;
        for (Bag bag : bag.each) {
            sum += bag.depth;
        }
        for (Bag bag : bag.get().each) sum += bag.depth;
        for (int count : new int[] {count, counts[count]}) for (Bag bag : bag.each) sum += count + bag.depth;
        for (int counts : counts) {
            sum += counts;
        }
        return sum + bag.depth + count + counts[0];
    }

    int eachInALambda() {
        int sum = 0;
        for (Bag bag : ((Supplier<List<Bag>>) () -> bag.each).get()) {
            sum += bag.depth;
        }
        return sum;
    }

    int afterALoop() {
        int sum = 0;
        for (int count = 0; count < 3; count++) {
            sum += count;
        }
        for (int count = 0, more = count; more < 3; more++) sum += count;
        for (sum = count; sum < count; sum += count) {
            int count = sum;
            sum += count;
        }
        return sum + count;
    }

    int resources() {
        try (Bag first = bag; Bag bag = first; Bag last = bag) {
            return bag.depth + last.depth;
        } catch (RuntimeException e) {
            return bag.depth;
        } finally {
            bag.close();
        }
    }

    int resourceThatIsAField() {
        final Bag held = bag;
        try (held; Bag bag = held.get()) {
            return bag.depth;
        } catch (IllegalStateException count) {
            return bag.depth + count.hashCode();
        } catch (RuntimeException e) {
            return count + bag.depth;
        } finally {
            count = bag.depth;
        }
    }

    int resourceInABlockAfterwards() {
        try (Bag bag = new Bag()) {
            count = bag.depth;
        }
        return bag.depth;
    }

    int inADoLoopsCondition() {
        do {
            Bag bag = new Bag();
            int count = bag.depth;
            this.count = count;
        } while (bag.depth > count);
        return count;
    }

    int patterns(Object o) {
        if (!(o instanceof Bag bag)) {
            return bag.depth;
        }
        return bag.depth;
    }

    int patternsInConditions(Object o) {
        int sum = o instanceof Bag bag ? bag.depth : bag.depth;
        sum += o instanceof Bag bag && bag.depth > 0 ? 1 : 0;
        sum += !(o instanceof Bag bag) || bag.depth > 0 ? bag.depth : 1;
        while (!(o instanceof Bag bag)) {
            o = bag;
        }
        return sum + bag.depth;
    }

    int patternIsOver(Object o) {
        if (o instanceof Bag bag) {
            count = bag.depth;
        } else {
            count = bag.depth;
        }
        return bag.depth;
    }

    record Pair(Object bag, int count) {
        static final int depth = 4;

        Pair {
            count = count + depth;
            int depth = count;
            count = depth;
        }

        Pair(int depth) {
            this(null, depth + Pair.depth);
        }

        int sum(int depth) {
            return count + depth + this.count;
        }
    }

    int recordPatterns(Object o) {
        if (o instanceof Pair(Bag bag, int count) && count > 0) {
            return bag.depth + count;
        }
        return bag.depth + count;
    }

    int rules(Object o) {
        return switch (o) {
            case Bag bag when bag.depth > count -> bag.depth;
            case Pair(Bag bag, int count) -> bag.depth + count;
            case Integer count -> {
                Bag bag = this.bag;
                yield bag.depth + count;
            }
            default -> bag.depth + count;
        };
    }

    int groups(int o) {
        int sum = 0;
        switch (o) {
            case limit:
                sum = count;
                int count = 2;
                sum += count;
                break;
            case 4:
                count = 5;
                sum += count;
                break;
            default:
                sum = bag.depth;
        }
        return sum + count;
    }

    int constantOfALocal(int o) {
        final int limit = 5;
        switch (o) {
            case limit:
                return limit;
            case OutOfScope.limit:
                return 1;
            default:
                return 0;
        }
    }

    int lambdas() {
        IntUnaryOperator one = count -> count + 1;
        Function<Bag, Integer> two = (Bag bag) -> bag.depth + count;
        IntSupplier three = () -> {
            int count = 4;
            return count + bag.depth;
        };
        Function<Integer, IntUnaryOperator> four = o -> count -> count + o;
        return one.applyAsInt(count) + two.apply(bag) + three.getAsInt() + four.apply(count).applyAsInt(count);
    }

    int annotatedLocal() {
        final int limit = 7;
        @Size(limit) int one = 1;
        @Size(limit)
        class Local {}
        return one + new Local().hashCode();
    }

    static class Base {
        Bag bag = new Bag();
        int count = 6;
    }

    int members(Bag bag, int count) {
        Object made = new Base() {
            int depth = bag.depth + count;

            int in() {
                int count = 9;
                return bag.depth + count;
            }
        };
        class Inherits extends Base {
            int in() {
                return bag.depth + count;
            }
        }
        class Declares {
            Bag bag = new Bag();

            int in() {
                return bag.depth + count;
            }
        }
        return new Inherits().in() + new Declares().in() + made.hashCode() + bag.depth + count;
    }

    int argumentsOfAnAnonymousClass(int count) {
        return new Object() {
            int count = 1;

            int in(int more) {
                return count + more;
            }
        }.in(count);
    }

    static int bag(int given) {
        return given;
    }

    int localTypes(int count) {
        record Held(@Size(limit) int count, int more) {
            static int depth = limit + 1;

            int in() {
                return count + more;
            }
        }
        enum Kind {
            ONE;

            static int count = limit;

            int in() {
                return count;
            }
        }
        interface Made {
            int count = limit;

            default int in() {
                return count;
            }
        }
        return new Held(count, limit).in() + Kind.ONE.in() + count + Made.count + Held.depth;
    }

    static class Count {
        int depth = 1;

        class Inner {
            int depth = 2;

            /** A name before `this` is a type's, whatever a variable is called. */
            int in(Count Count, Inner Inner) {
                return Count.this.depth + Count.depth + Inner.this.depth + Inner.depth;
            }
        }
    }

    interface Named {
        default int named() {
            return 1;
        }
    }

    static class Names implements Named {
        @Override
        public int named() {
            int Named = 2, Names = 3;
            IntSupplier up = Named.super::named;
            Supplier<Names> made = Names::new;
            Supplier<Object> self = () -> Names.this;
            return Named.super.named() + Named + Names + up.getAsInt() + made.hashCode() + self.hashCode();
        }
    }

    static class Outer {
        record Two(int one, int two) {}

        @interface Mark {}

        static class In {
            int in() {
                return 0;
            }
        }
    }

    record Three(int one) {}

    /** Types where an expression's names could stand. */
    int typesNamedLikeLocals(Object o) {
        int Outer = 1, Three = 2, OutOfScope = 3;
        Supplier<Outer.In> made = Outer.In::new;
        Supplier<Outer.In> deeper = OutOfScope.Outer.In::new;
        @Outer.Mark int marked = Outer;
        @OutOfScope.Outer.Mark int more = OutOfScope;
        if (o instanceof Three(int one)) {
            return one + Three;
        }
        Class<?> literal = Outer.In.class;
        return switch (o) {
            case Outer.Two(int one, int two) -> one + two + marked + more;
            case Three(var one) -> one;
            case Outer.In in -> in.in();
            default -> made.get().in() + deeper.get().in() + literal.hashCode();
        };
    }

    @Target({ElementType.TYPE, ElementType.TYPE_USE, ElementType.TYPE_PARAMETER})
    @interface Of {
        int value();
    }

    interface Limits {
        int limit = 4;
    }

    interface Holds<T> {}

    static class Made implements Limits {
        Made(int... given) {}
    }

    @Target(ElementType.PARAMETER)
    @interface Many {
        int[] value();
    }

    /** The compact constructor's body sees the component and the inherited constant too. */
    int headerWithACompactConstructor(int limit) {
        record Compact(@Many({1, limit}) int one, int count) implements Limits {
            Compact {
                count = one + limit;
            }
        }
        return new Compact(limit, limit).one();
    }

    /**
     * A record's members are in scope in its header (JLS 6.3). In a block below the variable's own, javac 21
     * has the other annotations of a local type, of a cast and of a created type hold the field, against JLS 6.4.1.
     */
    int headers(Object given) {
        final int limit = 2;
        @Of(limit) int here = (@Of(limit) int) 1;
        if (given == null) {
            @Of(limit)
            record Plain(@Of(limit) int one) implements @Of(limit) Limits {}
            class Named<@Of(limit) T extends @Of(limit) Object> extends @Of(limit) Made {}
            @Of(limit)
            enum Kind {}
            interface Face extends Holds<@Of(limit) String> {}
            @Of(limit) int below = (@Of(limit) int) 1;
            Object made = new @Of(limit) Made(limit);
            IntUnaryOperator f = (@Of(limit) int one) -> limit;
        }
        @Of(limit)
        record Plain(int one) implements @Of(limit) Limits {}
        record Header(@Of(limit) int one, List<@Of(limit) String> two, @Of(limit) int... more) implements Limits {}
        record Typed<@Of(limit) T extends @Of(limit) Object>(@Of(limit) T one) implements Limits {}
        record Own(@Of(limit) int one) {
            static final int limit = 6;
        }
        @Of(limit)
        class Named<@Of(limit) T extends @Of(limit) Object> extends @Of(limit) Made implements Holds<@Of(limit) String> {
            @Of(limit) int one = limit;
        }
        @Of(limit)
        enum Kind implements @Of(limit) Limits {
            ONE(limit),
            TWO(limit) {
                int two = limit;
            };

            Kind(@Of(limit) int of) {}
        }
        @Of(limit)
        interface Face<@Of(limit) T extends @Of(limit) Object> extends @Of(limit) Limits {
            int two = limit;
        }
        Object made = new @Of(limit) Made(limit) {
            int two = limit;
        };
        Object held = new Holds<@Of(limit) String>() {};
        return limit + made.hashCode() + held.hashCode();
    }

    static class count {
        static int depth = 8;
    }

    /** A variable, a method, a type and a label of one name. */
    int names(Bag Bag) {
        Bag bag = Bag;
        int depth = bag(bag.depth);
        count:
        for (int count = 0; count < 2; count++) {
            if (count == 1) {
                continue count;
            }
            break count;
        }
        count other = new count();
        IntUnaryOperator f = OutOfScope::bag;
        Supplier<Bag> g = bag::get;
        return depth + other.hashCode() + count + this.bag.next.depth + f.hashCode() + g.hashCode();
    }

    {
        int count = this.count;
        this.count = count + limit;
    }

    static {
        int limit = 1;
        Pair.class.cast(new Pair(limit));
    }

    int initialized = ((IntUnaryOperator) count -> count + limit).applyAsInt(count);
}
